//! Spike: the Slint shell against a text tool. A long-form prose editor with
//! inline marks, a 50,000-row segment grid with an active-segment editor, and
//! a keyboard workflow on the shell's action shortcuts and command palette.
//!
//! Options:
//! - `--dark`: start in the dark theme.
//! - `--rows <n>`: segment count (default 50000).
//! - `--words <n>`: scene length in words (default 6000).
//! - `--scene japanese|paragraph|paragraph-ja` with `--chars <n>` (default 20000): a Japanese
//!   scene with no spaces, or one paragraph (English or Japanese) with no line break.
//! - `--bench <dir>`: run the automated measurements, write `report.txt` and
//!   screenshots into `<dir>`, and quit.
//! - `--quick`: with `--bench`, only the two typing phases (for scene-length sweeps).
//! - `--hold <seconds>`: quit after that long (for scripted accessibility dumps).
//! - `--spell <language>|off`: the scene's spell checking language (default `en-GB`, then
//!   `en-US`, whichever the system has).
//!
//! What is measured and what still needs a person is in
//! `docs/slint-text-tools.md`.

mod bench;
mod data;

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::{Duration, Instant};

use slint::{ComponentHandle, Model, ModelNotify, ModelRc, ModelTracker, SharedString, VecModel};
use tools_frontend_slint::marks::{self, Mark, MarkColors, MarkKind};
use tools_frontend_slint::spell::{SpellAction, SpellSession};
use tools_frontend_slint::toasts::ToastManager;
use tools_frontend_slint::{Action, Commands, Menu, MenuItem, ShellWindow, ThemeName};

slint::include_modules!();
tools_frontend_slint::shell_window!(AppWindow);

pub struct Options {
    pub dark: bool,
    pub rows: usize,
    pub words: usize,
    /// `mixed` (the default), `japanese`, `paragraph` or `paragraph-ja`.
    pub scene: String,
    /// Length of the scenes that are sized in characters.
    pub chars: usize,
    pub bench: Option<String>,
    pub quick: bool,
    pub hold: Option<u64>,
    /// The language to spell check the scene in; `off` for none; empty for the default.
    pub spell: String,
}

fn options() -> Options {
    let mut args = std::env::args().skip(1);
    let mut options = Options {
        dark: false,
        rows: 50_000,
        words: 6_000,
        scene: "mixed".into(),
        chars: 20_000,
        bench: None,
        quick: false,
        hold: None,
        spell: String::new(),
    };
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--dark" => options.dark = true,
            "--rows" => {
                options.rows = args
                    .next()
                    .and_then(|value| value.parse().ok())
                    .unwrap_or(options.rows)
            }
            "--words" => {
                options.words = args
                    .next()
                    .and_then(|value| value.parse().ok())
                    .unwrap_or(options.words)
            }
            "--scene" => options.scene = args.next().unwrap_or(options.scene),
            "--chars" => {
                options.chars = args
                    .next()
                    .and_then(|value| value.parse().ok())
                    .unwrap_or(options.chars)
            }
            "--bench" => options.bench = args.next(),
            "--quick" => options.quick = true,
            "--hold" => options.hold = args.next().and_then(|value| value.parse().ok()),
            "--spell" => options.spell = args.next().unwrap_or_default(),
            other => eprintln!("ignoring unknown argument {other}"),
        }
    }
    options
}

fn status(code: u8) -> SegmentStatus {
    match code {
        0 => SegmentStatus::Untranslated,
        1 => SegmentStatus::Draft,
        2 => SegmentStatus::Translated,
        3 => SegmentStatus::Reviewed,
        _ => SegmentStatus::Rejected,
    }
}

/// The grid's model. It keeps the compact segments and builds a row (marked
/// source, tag chips) only when Slint asks for one, which is for the rows on
/// screen.
pub struct SegmentModel {
    pub segments: RefCell<Vec<data::Segment>>,
    colors: Cell<MarkColors>,
    notify: ModelNotify,
    /// Rows built since the last reset, for the measurements.
    pub built: Cell<u64>,
}

impl SegmentModel {
    fn new(segments: Vec<data::Segment>, colors: MarkColors) -> Self {
        Self {
            segments: RefCell::new(segments),
            colors: Cell::new(colors),
            notify: ModelNotify::default(),
            built: Cell::new(0),
        }
    }

    pub fn build_row(&self, index: usize) -> Option<SegmentRow> {
        let segments = self.segments.borrow();
        let segment = segments.get(index)?;
        let source_tags = data::tags(&segment.source);
        let tag_problem = segment.status > 0 && data::tags(&segment.target) != source_tags;
        Some(SegmentRow {
            id: index as i32 + 1,
            status: status(segment.status),
            source: marks::styled(
                &segment.source,
                &data::find_marks(&segment.source),
                &self.colors.get(),
            ),
            source_plain: segment.source.as_str().into(),
            target: segment.target.as_str().into(),
            tags: ModelRc::new(VecModel::from(
                source_tags
                    .into_iter()
                    .map(SharedString::from)
                    .collect::<Vec<_>>(),
            )),
            tag_problem,
        })
    }

    fn update(&self, index: usize, change: impl FnOnce(&mut data::Segment)) {
        if let Some(segment) = self.segments.borrow_mut().get_mut(index) {
            change(segment);
        }
        self.notify.row_changed(index);
    }

    fn set_colors(&self, colors: MarkColors) {
        self.colors.set(colors);
        self.notify.reset();
    }
}

impl Model for SegmentModel {
    type Data = SegmentRow;
    fn row_count(&self) -> usize {
        self.segments.borrow().len()
    }
    fn row_data(&self, row: usize) -> Option<SegmentRow> {
        self.built.set(self.built.get() + 1);
        self.build_row(row)
    }
    fn model_tracker(&self) -> &dyn ModelTracker {
        &self.notify
    }
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
}

pub struct App {
    pub window: AppWindow,
    pub model: Rc<SegmentModel>,
    pub toasts: ToastManager,
    dark: Cell<bool>,
    scene_marks: RefCell<Vec<Mark>>,
    /// Spell checking for the scene, when the system has a checker for the language.
    spell: Option<SpellSession>,
    /// The misspelled word the scene's context menu was opened on.
    spell_range: RefCell<Option<std::ops::Range<usize>>>,
    /// How long the last scene re-mark took (find the marks, build the styled text).
    pub last_mark_time: Cell<Duration>,
}

impl App {
    fn colors(&self) -> MarkColors {
        MarkColors::from(
            if self.dark.get() {
                ThemeName::Dark
            } else {
                ThemeName::Light
            }
            .palette(),
        )
    }

    /// Finds the scene's marks again and shows them. Called on every edit.
    pub fn remark_scene(&self, text: &str) {
        let started = Instant::now();
        let found = match &self.spell {
            Some(session) => {
                let mut found = data::find_structure(text);
                // A glossary term is known vocabulary whatever the dictionary says of its words.
                let mut terms: Vec<_> = found
                    .iter()
                    .filter(|mark| mark.kind == MarkKind::Glossary)
                    .map(|mark| mark.range.clone())
                    .collect();
                terms.sort_by_key(|range| range.start);
                let in_a_term = |range: &std::ops::Range<usize>| {
                    let after = terms.partition_point(|term| term.start <= range.start);
                    terms[after.saturating_sub(3)..after]
                        .iter()
                        .any(|term| range.end <= term.end)
                };
                found.extend(
                    session
                        .marks(text)
                        .into_iter()
                        .filter(|mark| !in_a_term(&mark.range)),
                );
                data::sort_marks(&mut found);
                found
            }
            None => data::find_marks(text),
        };
        self.window
            .set_scene_decorations(tools_frontend_slint::editor_marks!(&found));
        *self.scene_marks.borrow_mut() = found;
        self.last_mark_time.set(started.elapsed());
    }

    /// The scene's context menu is opening at `offset`: on a misspelled word, offer its corrections.
    fn spelling_menu(&self, offset: usize) {
        let text = self.window.get_scene_text();
        // From what is marked, not from the checker: a word of a glossary term is not marked.
        let range = self
            .scene_marks
            .borrow()
            .iter()
            .find(|mark| {
                mark.kind == MarkKind::Squiggle
                    && mark.range.start <= offset
                    && offset <= mark.range.end
            })
            .map(|mark| mark.range.clone());
        let items = match (&self.spell, &range) {
            (Some(session), Some(range)) => session.menu(&text[range.clone()]),
            _ => Vec::new(),
        };
        self.window
            .set_scene_context_items(tools_frontend_slint::spell_menu!(&items));
        *self.spell_range.borrow_mut() = range;
    }

    /// An item of the scene's context menu that is not the editor's own was chosen.
    fn spelling_action(&self, action_id: &str) {
        let (Some(session), Some(range)) = (&self.spell, self.spell_range.borrow().clone()) else {
            return;
        };
        match session.resolve(action_id, range) {
            // One undoable edit; the editor reports it and the scene is marked again.
            Some(SpellAction::Replace { range, with }) => self.window.invoke_replace_in_scene(
                range.start as i32,
                range.end as i32,
                with.into(),
            ),
            Some(SpellAction::Recheck) => self.remark_scene(&self.window.get_scene_text()),
            None => {}
        }
    }

    fn remark_target(&self, text: &str) {
        self.window
            .set_target_decorations(tools_frontend_slint::editor_marks!(&data::find_marks(text)));
    }

    fn load_target(&self, index: usize) {
        if let Some(segment) = self.model.segments.borrow().get(index) {
            let status = [
                "untranslated",
                "draft",
                "translated",
                "reviewed",
                "rejected",
            ][segment.status.min(4) as usize];
            self.window.set_current_announcement(
                format!("Segment {}, {status}: {}", index + 1, segment.source).into(),
            );
        }
        let target = self
            .model
            .segments
            .borrow()
            .get(index)
            .map(|segment| segment.target.clone())
            .unwrap_or_default();
        self.remark_target(&target);
        self.window.set_target_text(target.into());
    }

    fn set_theme(&self, dark: bool) {
        self.dark.set(dark);
        self.window.set_theme(if dark {
            ThemeName::Dark
        } else {
            ThemeName::Light
        });
        self.model.set_colors(self.colors());
        self.remark_scene(&self.window.get_scene_text());
        self.remark_target(&self.window.get_target_text());
    }

    /// Selects the next mark after the caret in the scene, wrapping.
    fn next_mark(&self) {
        let caret = self
            .window
            .get_scene_cursor()
            .max(self.window.get_scene_anchor()) as usize;
        let marks = self.scene_marks.borrow();
        let Some(mark) = marks
            .iter()
            .find(|mark| mark.range.start >= caret && mark.range.end > caret)
            .or_else(|| marks.first())
        else {
            self.toasts.info("No marks in the scene.");
            return;
        };
        self.window.invoke_focus_scene();
        self.window
            .invoke_select_in_scene(mark.range.start as i32, mark.range.end as i32);
    }

    fn follow_mark(&self) {
        let caret = self.window.get_scene_cursor() as usize;
        match marks::mark_at(&self.scene_marks.borrow(), caret) {
            Some(mark) => self
                .toasts
                .info(format!("{:?} under the caret: {}", mark.kind, mark.target)),
            None => self.toasts.info("Nothing marked under the caret."),
        };
    }

    fn confirm_segment(&self) {
        let row = self.window.get_current_row().max(0) as usize;
        self.model.update(row, |segment| segment.status = 2);
        self.window.invoke_select_row(row as i32 + 1);
    }
}

fn commands(app: &Rc<App>) -> Rc<Commands> {
    let action = |id: &str, label: &str, shortcut: &str, group: &str, run: Box<dyn Fn(&App)>| {
        let app = Rc::downgrade(app);
        Action::new(id, label)
            .shortcut(shortcut)
            .group(group)
            .on_invoke(move || {
                if let Some(app) = app.upgrade() {
                    run(&app);
                }
            })
    };
    let actions = vec![
        action(
            "file.save",
            "Save",
            "Ctrl S",
            "File",
            Box::new(|app| {
                drop(
                    app.toasts
                        .success("Saved (nothing is written in the spike)."),
                )
            }),
        ),
        action(
            "view.marks",
            "Toggle inline marks",
            "Ctrl M",
            "View",
            Box::new(|app| app.window.set_marks_on(!app.window.get_marks_on())),
        ),
        action(
            "view.theme",
            "Toggle theme",
            "Ctrl Shift D",
            "View",
            Box::new(|app| app.set_theme(!app.dark.get())),
        ),
        action(
            "go.scene",
            "Focus the scene editor",
            "Ctrl E",
            "Go",
            Box::new(|app| app.window.invoke_focus_scene()),
        ),
        action(
            "go.grid",
            "Focus the segment grid",
            "Ctrl G",
            "Go",
            Box::new(|app| app.window.invoke_focus_grid()),
        ),
        action(
            "go.target",
            "Focus the target editor",
            "Ctrl T",
            "Go",
            Box::new(|app| app.window.invoke_focus_target()),
        ),
        action(
            "go.next-mark",
            "Next mark in the scene",
            "F8",
            "Go",
            Box::new(App::next_mark),
        ),
        action(
            "go.follow-mark",
            "Follow the mark under the caret",
            "F12",
            "Go",
            Box::new(App::follow_mark),
        ),
        action(
            "segment.confirm",
            "Confirm segment and go to the next",
            "Ctrl Enter",
            "Segment",
            Box::new(App::confirm_segment),
        ),
        action(
            "segment.next",
            "Next segment",
            "Alt Down",
            "Segment",
            Box::new(|app| {
                app.window
                    .invoke_select_row(app.window.get_current_row() + 1)
            }),
        ),
        action(
            "segment.previous",
            "Previous segment",
            "Alt Up",
            "Segment",
            Box::new(|app| {
                app.window
                    .invoke_select_row(app.window.get_current_row() - 1)
            }),
        ),
    ];
    let menu = |id: &str, label: &str, items: &[&str]| {
        Menu::new(
            id,
            label,
            items.iter().map(|item| MenuItem::of(*item)).collect(),
        )
    };
    Rc::new(Commands::new(
        actions,
        vec![
            menu("file", "File", &["file.save"]),
            menu("view", "View", &["view.marks", "view.theme"]),
            menu(
                "go",
                "Go",
                &[
                    "go.scene",
                    "go.grid",
                    "go.target",
                    "go.next-mark",
                    "go.follow-mark",
                ],
            ),
            menu(
                "segment",
                "Segment",
                &["segment.confirm", "segment.next", "segment.previous"],
            ),
        ],
    ))
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let options = options();
    let mut report = bench::Report::default();

    let started = Instant::now();
    let scene = match options.scene.as_str() {
        "japanese" => data::scene_japanese(options.chars),
        "paragraph" => data::one_paragraph(options.chars, false),
        "paragraph-ja" => data::one_paragraph(options.chars, true),
        _ => data::scene(options.words),
    };
    report.line(format!(
        "scene: {} words, {} chars, {} bytes, {} paragraphs (generated in {:.1} ms)",
        scene.split_whitespace().count(),
        scene.chars().count(),
        scene.len(),
        scene.split("\n\n").count(),
        started.elapsed().as_secs_f64() * 1000.0
    ));

    let memory_before = bench::private_memory_mb();
    let started = Instant::now();
    let segments = data::segments(options.rows);
    let segment_bytes: usize = segments
        .iter()
        .map(|segment| {
            segment.source.len() + segment.target.len() + std::mem::size_of::<data::Segment>()
        })
        .sum();
    report.line(format!(
        "segments: {} rows, {:.1} MB of Rust data (strings + structs), generated in {:.1} ms",
        segments.len(),
        segment_bytes as f64 / 1_048_576.0,
        started.elapsed().as_secs_f64() * 1000.0
    ));

    let window = AppWindow::new()?;
    window.install_runtime();
    let toasts = tools_frontend_slint::install_toasts(&window);
    let colors = MarkColors::from(
        if options.dark {
            ThemeName::Dark
        } else {
            ThemeName::Light
        }
        .palette(),
    );
    let model = Rc::new(SegmentModel::new(segments, colors));
    let spell = match options.spell.as_str() {
        "off" => None,
        "" => SpellSession::for_language("en-GB").or_else(|| SpellSession::for_language("en-US")),
        language => SpellSession::for_language(language),
    };
    report.line(format!(
        "spelling: {}",
        spell
            .as_ref()
            .map(|session| session.language().to_owned())
            .unwrap_or_else(|| "no checker; a fixed list of typos".into())
    ));
    let app = Rc::new(App {
        window,
        model: model.clone(),
        toasts,
        dark: Cell::new(options.dark),
        scene_marks: RefCell::default(),
        spell,
        spell_range: RefCell::default(),
        last_mark_time: Cell::default(),
    });
    let window = &app.window;
    window.set_theme(if options.dark {
        ThemeName::Dark
    } else {
        ThemeName::Light
    });
    window.set_commands(commands(&app));

    window.set_scene_words(scene.split_whitespace().count() as i32);
    app.remark_scene(&scene);
    report.line(format!(
        "scene marks: {} found and styled in {:.2} ms",
        app.scene_marks.borrow().len(),
        app.last_mark_time.get().as_secs_f64() * 1000.0
    ));
    window.set_scene_text(scene.into());
    window.set_segments(ModelRc::from(model.clone()));
    app.load_target(0);
    report.memory(
        "after the lazy 50k-row model and the scene are set",
        memory_before,
    );

    let weak = Rc::downgrade(&app);
    window.on_scene_edited(move |text| {
        if let Some(app) = weak.upgrade() {
            app.remark_scene(&text);
        }
    });
    let weak = Rc::downgrade(&app);
    window.on_target_edited(move |text| {
        if let Some(app) = weak.upgrade() {
            let row = app.window.get_current_row().max(0) as usize;
            app.model.update(row, |segment| {
                segment.target = text.to_string();
                if segment.status != 1 {
                    segment.status = 1;
                }
            });
            app.remark_target(&text);
        }
    });
    let weak = Rc::downgrade(&app);
    window.on_scene_context_opening(move |offset| {
        if let Some(app) = weak.upgrade() {
            app.spelling_menu(offset.max(0) as usize);
        }
    });
    let weak = Rc::downgrade(&app);
    window.on_scene_context_action(move |action_id| {
        if let Some(app) = weak.upgrade() {
            app.spelling_action(&action_id);
        }
    });
    let weak = Rc::downgrade(&app);
    window.on_mark_activated(move |target| {
        if let Some(app) = weak.upgrade() {
            app.toasts.info(format!("Activated: {target}"));
        }
    });
    let weak = Rc::downgrade(&app);
    window.on_row_selected(move |index| {
        if let Some(app) = weak.upgrade() {
            app.load_target(index.max(0) as usize);
        }
    });

    window.show()?;
    if let Some(directory) = options.bench {
        bench::run(app.clone(), report, directory, options.quick, memory_before);
    } else {
        for line in &report.lines {
            println!("{line}");
        }
        window.invoke_focus_scene();
    }
    if let Some(seconds) = options.hold {
        slint::Timer::single_shot(Duration::from_secs(seconds), || {
            let _ = slint::quit_event_loop();
        });
    }
    slint::run_event_loop()?;
    Ok(())
}
