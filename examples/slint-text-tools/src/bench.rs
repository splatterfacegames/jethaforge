//! The automated part of the spike: scripted typing, scrolling and selection
//! against the real window (winit and Skia), timed per frame, plus a pixel
//! comparison of the mark overlay against the plain TextInput.
//!
//! Input is injected with `Window::dispatch_event`, so it goes through Slint's
//! focus, key and scroll handling but not through the OS: this says nothing
//! about the IME or about a screen reader.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::{Duration, Instant};

use slint::platform::{Key, WindowEvent};
use slint::{ComponentHandle, LogicalPosition, SharedString};

use crate::{App, AppWindow};

#[derive(Default)]
pub struct Report {
    pub lines: Vec<String>,
}

impl Report {
    pub fn line(&mut self, line: impl Into<String>) {
        let line = line.into();
        println!("{line}");
        self.lines.push(line);
    }

    pub fn memory(&mut self, label: &str, before: Option<f64>) {
        match (before, private_memory_mb()) {
            (Some(before), Some(now)) => self.line(format!(
                "memory {label}: {now:.1} MB private ({:+.1} MB)",
                now - before
            )),
            _ => self.line(format!(
                "memory {label}: not measured (needs PowerShell on Windows)"
            )),
        }
    }
}

/// The machine's processor name, for the report.
pub fn processor() -> String {
    let named = std::process::Command::new("powershell")
        .args([
            "-NoProfile",
            "-Command",
            "(Get-CimInstance Win32_Processor).Name",
        ])
        .output()
        .ok();
    named
        .map(|output| String::from_utf8_lossy(&output.stdout).trim().to_owned())
        .filter(|name| !name.is_empty())
        .unwrap_or_else(|| "unknown processor".to_owned())
}

/// The process's private bytes, asked of PowerShell so the spike needs no
/// extra dependency. `None` off Windows or when PowerShell isn't there.
pub fn private_memory_mb() -> Option<f64> {
    if !cfg!(windows) {
        return None;
    }
    let output = std::process::Command::new("powershell")
        .args([
            "-NoProfile",
            "-Command",
            &format!(
                "(Get-Process -Id {}).PrivateMemorySize64",
                std::process::id()
            ),
        ])
        .output()
        .ok()?;
    String::from_utf8_lossy(&output.stdout)
        .trim()
        .parse::<f64>()
        .ok()
        .map(|bytes| bytes / 1_048_576.0)
}

fn press(window: &AppWindow, text: impl Into<SharedString>) {
    let text = text.into();
    window
        .window()
        .dispatch_event(WindowEvent::KeyPressed { text: text.clone() });
    window
        .window()
        .dispatch_event(WindowEvent::KeyReleased { text });
}

fn chord(window: &AppWindow, modifier: Key, text: impl Into<SharedString>) {
    window.window().dispatch_event(WindowEvent::KeyPressed {
        text: modifier.into(),
    });
    press(window, text);
    window.window().dispatch_event(WindowEvent::KeyReleased {
        text: modifier.into(),
    });
}

fn wheel(window: &AppWindow, x: f32, y: f32, delta_y: f32) {
    let position = LogicalPosition::new(x, y);
    window
        .window()
        .dispatch_event(WindowEvent::PointerMoved { position });
    window
        .window()
        .dispatch_event(WindowEvent::PointerScrolled {
            position,
            delta_x: 0.0,
            delta_y,
        });
}

/// The end of the paragraph nearest the middle of the scene.
fn middle_offset(text: &str) -> i32 {
    let half = text.len() / 2;
    let mut at = half;
    while !text.is_char_boundary(at) {
        at += 1;
    }
    (at + text[at..].find('\n').unwrap_or(0)) as i32
}

type Setup = Box<dyn Fn(&App)>;
type Step = Box<dyn Fn(&App, u32)>;

struct Phase {
    name: &'static str,
    frames: u32,
    setup: Setup,
    step: Step,
}

fn phase(
    name: &'static str,
    frames: u32,
    setup: impl Fn(&App) + 'static,
    step: impl Fn(&App, u32) + 'static,
) -> Phase {
    Phase {
        name,
        frames,
        setup: Box::new(setup),
        step: Box::new(step),
    }
}

const TYPED: &str = "the keeper climbed the lighthouse stair again. ";
const TYPED_JA: &str = "灯台守はまた階段を上った。";

fn type_at_middle(marks: bool) -> impl Fn(&App) {
    move |app| {
        app.window.set_marks_on(marks);
        app.window.invoke_focus_scene();
        let middle = middle_offset(&app.window.get_scene_text());
        app.window.invoke_select_in_scene(middle, middle);
    }
}

fn phases(quick: bool) -> Vec<Phase> {
    let mut all = all_phases();
    if quick {
        // The two typing phases: the numbers that depend on the scene's length.
        all.truncate(2);
    }
    all
}

fn all_phases() -> Vec<Phase> {
    let type_latin = |app: &App, index: u32| {
        press(
            &app.window,
            TYPED
                .chars()
                .nth(index as usize % TYPED.chars().count())
                .unwrap()
                .to_string(),
        )
    };
    let type_japanese = |app: &App, index: u32| {
        press(
            &app.window,
            TYPED_JA
                .chars()
                .nth(index as usize % TYPED_JA.chars().count())
                .unwrap()
                .to_string(),
        )
    };
    vec![
        phase(
            "editor: type 200 Latin characters mid-scene, marks off",
            200,
            type_at_middle(false),
            type_latin,
        ),
        phase(
            "editor: type 200 Latin characters mid-scene, marks on",
            200,
            type_at_middle(true),
            type_latin,
        ),
        phase(
            "editor: type 200 Japanese characters mid-scene, marks on",
            200,
            type_at_middle(true),
            type_japanese,
        ),
        phase(
            "editor: Backspace x100 mid-scene, marks on",
            100,
            |_| {},
            |app, _| press(&app.window, Key::Backspace),
        ),
        phase(
            "editor: undo/redo x40, marks on",
            40,
            |_| {},
            |app, index| {
                chord(
                    &app.window,
                    Key::Control,
                    if index % 2 == 0 { "z" } else { "y" },
                )
            },
        ),
        phase(
            "editor: arrow Down x200 (caret moves, view follows), marks on",
            200,
            |_| {},
            |app, _| press(&app.window, Key::DownArrow),
        ),
        phase(
            "editor: wheel scroll 300 x 60px, marks on",
            300,
            |app| app.window.invoke_scroll_scene(0.0),
            |app, _| wheel(&app.window, 300.0, 400.0, -60.0),
        ),
        phase(
            "editor: wheel scroll 300 x 60px, marks off",
            300,
            |app| {
                app.window.set_marks_on(false);
                app.window.invoke_scroll_scene(0.0);
            },
            |app, _| wheel(&app.window, 300.0, 400.0, -60.0),
        ),
        phase(
            "editor: Ctrl+End / Ctrl+Home x40, marks on",
            40,
            |app| {
                app.window.set_marks_on(true);
                app.window.invoke_focus_scene();
            },
            |app, index| {
                chord(
                    &app.window,
                    Key::Control,
                    if index % 2 == 0 { Key::End } else { Key::Home },
                )
            },
        ),
        phase(
            "grid: wheel scroll 300 x 96px (3 rows a frame)",
            300,
            |app| app.window.invoke_scroll_grid(0.0),
            |app, _| wheel(&app.window, 960.0, 300.0, -96.0),
        ),
        phase(
            "grid: jump to a far offset every frame x200 (every visible row rebuilt)",
            200,
            |_| {},
            |app, index| {
                let rows = app.model.segments.borrow().len() as f32;
                app.window.invoke_scroll_grid(
                    ((index as f32 * 0.618_034).fract() * (rows - 40.0) * 32.0).max(0.0),
                );
            },
        ),
        phase(
            "grid: arrow Down x200 (selection moves, target loads)",
            200,
            |app| {
                app.window.invoke_scroll_grid(0.0);
                app.window.invoke_select_row(0);
                app.window.invoke_focus_grid();
            },
            |app, _| press(&app.window, Key::DownArrow),
        ),
        phase(
            "grid: type 100 characters into the target (row updates in place)",
            100,
            |app| app.window.invoke_focus_target(),
            |app, index| {
                press(
                    &app.window,
                    TYPED
                        .chars()
                        .nth(index as usize % TYPED.chars().count())
                        .unwrap()
                        .to_string(),
                )
            },
        ),
    ]
}

fn summary(values: &[f64]) -> String {
    if values.is_empty() {
        return "no samples".to_owned();
    }
    let mut sorted = values.to_vec();
    sorted.sort_by(f64::total_cmp);
    let at = |p: f64| sorted[((sorted.len() as f64 - 1.0) * p).round() as usize];
    format!(
        "median {:.2}, p95 {:.2}, max {:.2}",
        at(0.5),
        at(0.95),
        sorted[sorted.len() - 1]
    )
}

#[derive(Default)]
struct Frames {
    before: Option<Instant>,
    /// CPU time between Slint's BeforeRendering and AfterRendering, per frame.
    render: Vec<f64>,
    stamps: Vec<Instant>,
}

struct Run {
    app: Rc<App>,
    report: RefCell<Report>,
    directory: String,
    phases: Vec<Phase>,
    frames: Rc<RefCell<Frames>>,
    current: Cell<usize>,
    set_up: Cell<bool>,
    issued: Cell<u32>,
    steps: RefCell<Vec<f64>>,
    marks: RefCell<Vec<f64>>,
    quick: bool,
    memory_at_start: Option<f64>,
}

thread_local! {
    /// The run in progress, for the frame-driven ticks.
    static RUN: RefCell<Option<Rc<Run>>> = const { RefCell::new(None) };
}

/// Runs the next step right after a frame, without waiting on a timer (Windows
/// timers are too coarse to pace 60 Hz frames).
fn tick_soon() {
    let _ = slint::invoke_from_event_loop(|| {
        let run = RUN.with(|run| run.borrow().clone());
        if let Some(run) = run
            && !run.tick()
        {
            RUN.with(|run| run.borrow_mut().take());
        }
    });
}

impl Run {
    fn tick(&self) -> bool {
        let window = &self.app.window;
        let done = self.frames.borrow().stamps.len() as u32;
        let Some(phase) = self.phases.get(self.current.get()) else {
            self.finish();
            return false;
        };
        if !self.set_up.get() {
            // Ten idle frames first, so the first layout is not in the numbers.
            if self.current.get() == 0 && done < 10 {
                window.window().request_redraw();
                return true;
            }
            (phase.setup)(&self.app);
            self.set_up.set(true);
            self.issued.set(0);
            self.steps.borrow_mut().clear();
            self.marks.borrow_mut().clear();
            self.app.model.built.set(0);
            let mut frames = self.frames.borrow_mut();
            frames.render.clear();
            frames.stamps.clear();
            drop(frames);
            window.window().request_redraw();
            return true;
        }
        // The setup's own frame is frame zero; each step waits for the last one's frame.
        if done < self.issued.get() + 1 {
            return true;
        }
        if self.issued.get() == phase.frames {
            let frames = self.frames.borrow();
            let intervals: Vec<f64> = frames
                .stamps
                .windows(2)
                .map(|pair| (pair[1] - pair[0]).as_secs_f64() * 1000.0)
                .collect();
            let mut report = self.report.borrow_mut();
            report.line(format!("[{}]", phase.name));
            report.line(format!(
                "    input handling ms: {}",
                summary(&self.steps.borrow())
            ));
            report.line(format!(
                "    render ms:         {}",
                summary(&frames.render[1.min(frames.render.len())..])
            ));
            report.line(format!("    frame interval ms: {}", summary(&intervals)));
            if phase.name.starts_with("editor")
                && self.marks.borrow().iter().any(|time| *time > 0.0)
            {
                report.line(format!(
                    "    of which re-marking the scene ms: {}",
                    summary(&self.marks.borrow())
                ));
            }
            if phase.name.starts_with("grid") {
                report.line(format!(
                    "    rows built by the model: {} ({:.1} a frame)",
                    self.app.model.built.get(),
                    self.app.model.built.get() as f64 / phase.frames as f64
                ));
            }
            report.memory("after this phase", self.memory_at_start);
            drop(report);
            drop(frames);
            self.current.set(self.current.get() + 1);
            self.set_up.set(false);
            return true;
        }
        self.app.last_mark_time.set(Duration::ZERO);
        let started = Instant::now();
        (phase.step)(&self.app, self.issued.get());
        self.steps
            .borrow_mut()
            .push(started.elapsed().as_secs_f64() * 1000.0);
        self.marks
            .borrow_mut()
            .push(self.app.last_mark_time.get().as_secs_f64() * 1000.0);
        self.issued.set(self.issued.get() + 1);
        window.window().request_redraw();
        true
    }

    fn snapshot(&self, name: &str) -> Option<slint::SharedPixelBuffer<slint::Rgba8Pixel>> {
        let snapshot = match self.app.window.window().take_snapshot() {
            Ok(snapshot) => snapshot,
            Err(error) => {
                self.report
                    .borrow_mut()
                    .line(format!("snapshot {name} failed: {error}"));
                return None;
            }
        };
        let path = std::path::Path::new(&self.directory).join(format!("{name}.png"));
        let write = || -> Result<(), Box<dyn std::error::Error>> {
            let mut encoder = png::Encoder::new(
                std::io::BufWriter::new(std::fs::File::create(&path)?),
                snapshot.width(),
                snapshot.height(),
            );
            encoder.set_color(png::ColorType::Rgba);
            encoder.set_depth(png::BitDepth::Eight);
            encoder
                .write_header()?
                .write_image_data(snapshot.as_bytes())?;
            Ok(())
        };
        if let Err(error) = write() {
            self.report
                .borrow_mut()
                .line(format!("could not write {}: {error}", path.display()));
        }
        Some(snapshot)
    }

    /// Renders the scene pane with marks off and with marks on but none to draw, and
    /// counts the pixels that differ: the decoration layer itself must draw nothing.
    fn compare_overlay(&self, label: &str, scroll: f32) {
        let window = &self.app.window;
        window.invoke_focus_grid();
        window.set_marks_on(false);
        window.invoke_scroll_scene(scroll);
        let scroll = window.get_scene_scroll();
        let plain = self.snapshot(&format!("overlay-{label}-plain"));
        // The decorations draw over the same TextInput: with none of them, nothing may change.
        window.set_scene_decorations(slint::ModelRc::default());
        window.set_marks_on(true);
        let overlay = self.snapshot(&format!("overlay-{label}-styled"));
        let (Some(plain), Some(overlay)) = (plain, overlay) else {
            return;
        };
        let scale = window.window().scale_factor();
        let (width, height) = (plain.width() as usize, plain.height() as usize);
        // The scene pane's text area: left half, below the header and pane title.
        let (left, right) = (0, width / 2 - (12.0 * scale) as usize);
        let (top, bottom) = ((80.0 * scale) as usize, height - (30.0 * scale) as usize);
        let (a, b) = (plain.as_bytes(), overlay.as_bytes());
        let (mut differing, mut worst, mut ink) = (0usize, 0u8, 0usize);
        for y in top..bottom {
            for x in left..right {
                let at = (y * width + x) * 4;
                let delta = (0..3)
                    .map(|channel| a[at + channel].abs_diff(b[at + channel]))
                    .max()
                    .unwrap_or(0);
                // Pixels the text touches at all, to scale the difference against.
                if a[at] < 200 || a[at + 1] < 200 || a[at + 2] < 200 {
                    ink += 1;
                }
                if delta > 24 {
                    differing += 1;
                }
                worst = worst.max(delta);
            }
        }
        self.report.borrow_mut().line(format!(
            "overlay alignment at scroll {scroll:.0}px ({label}): {differing} of {ink} text pixels differ by more than 24/255 (worst channel difference {worst}); compared {}x{} px at scale {scale}",
            right - left,
            bottom - top
        ));
    }

    fn finish(&self) {
        let window = &self.app.window;
        let size = window.window().size();
        self.report.borrow_mut().line(format!(
            "window: {}x{} physical px at scale factor {}",
            size.width,
            size.height,
            window.window().scale_factor()
        ));
        if self.quick {
            self.write_report();
            return;
        }
        self.compare_overlay("top", 0.0);
        self.compare_overlay("deep", 1.0e7);
        // The real marks again, for the screenshots in the write-up.
        self.app.remark_scene(&window.get_scene_text());
        window.invoke_scroll_scene(0.0);
        window.invoke_scroll_grid(0.0);
        window.invoke_select_row(2);
        self.snapshot("spike-light");
        self.app.set_theme(true);
        self.snapshot("spike-dark");
        self.app.set_theme(false);

        // What the lazy model saves: every row built up front instead.
        let before = private_memory_mb();
        let started = Instant::now();
        let rows: Vec<crate::SegmentRow> = (0..self.app.model.segments.borrow().len())
            .filter_map(|index| self.app.model.build_row(index))
            .collect();
        let mut report = self.report.borrow_mut();
        report.line(format!(
            "eager model: {} rows built in {:.0} ms ({:.1} us a row)",
            rows.len(),
            started.elapsed().as_secs_f64() * 1000.0,
            started.elapsed().as_secs_f64() * 1.0e6 / rows.len().max(1) as f64
        ));
        report.memory(
            "with every row built up front (not what the spike does)",
            before,
        );
        drop(rows);
        report.memory("at the end of the run", self.memory_at_start);
        drop(report);
        self.write_report();
    }

    fn write_report(&self) {
        let path = std::path::Path::new(&self.directory).join("report.txt");
        if let Err(error) = std::fs::write(&path, self.report.borrow().lines.join("\n") + "\n") {
            eprintln!("could not write {}: {error}", path.display());
        }
        let _ = slint::quit_event_loop();
    }
}

pub fn run(
    app: Rc<App>,
    mut report: Report,
    directory: String,
    quick: bool,
    memory_at_start: Option<f64>,
) {
    let _ = std::fs::create_dir_all(&directory);
    report.line(format!(
        "machine: {}, {}",
        processor(),
        std::env::consts::OS
    ));
    let frames: Rc<RefCell<Frames>> = Rc::default();
    let record = frames.clone();
    let notifier = app.window.window().set_rendering_notifier(move |state, _| {
        let mut frames = record.borrow_mut();
        match state {
            slint::RenderingState::BeforeRendering => frames.before = Some(Instant::now()),
            slint::RenderingState::AfterRendering => {
                let now = Instant::now();
                if let Some(before) = frames.before.take() {
                    frames.render.push((now - before).as_secs_f64() * 1000.0);
                }
                frames.stamps.push(now);
                tick_soon();
            }
            _ => {}
        }
    });
    if let Err(error) = notifier {
        report.line(format!(
            "no rendering notifier ({error}); frame times are not measured"
        ));
    }
    let run = Rc::new(Run {
        app,
        report: RefCell::new(report),
        directory,
        phases: phases(quick),
        frames,
        current: Cell::new(0),
        set_up: Cell::new(false),
        issued: Cell::new(0),
        steps: RefCell::default(),
        marks: RefCell::default(),
        quick,
        memory_at_start,
    });
    RUN.with(|slot| *slot.borrow_mut() = Some(run));
    // Every frame schedules the next tick; a slow timer restarts the chain if
    // a tick ever fails to produce a frame.
    let timer = Rc::new(slint::Timer::default());
    let keep = timer.clone();
    let seen = Cell::new((0usize, 0u32));
    timer.start(slint::TimerMode::Repeated, Duration::from_millis(250), move || {
        let Some(run) = RUN.with(|run| run.borrow().clone()) else {
            keep.stop();
            return;
        };
        // A window that is covered or minimised is not rendered, and the run would wait
        // for its next frame for ever. Give up after ten seconds without one.
        let frames = run.frames.borrow().stamps.len();
        let (last, stalled) = seen.get();
        let stalled = if frames == last { stalled + 1 } else { 0 };
        seen.set((frames, stalled));
        if stalled >= 40 {
            run.report.borrow_mut().line("STALLED: no frame for 10 s (is the window covered or minimised?); the run is incomplete");
            run.write_report();
            std::process::exit(2);
        }
        run.app.window.window().request_redraw();
    });
    tick_soon();
}
