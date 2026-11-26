//! Geometry and navigation for `ThreadMap`: threads that run left to right
//! across columns, on lanes, with beats on them and shared scenes across them.
//!
//! The app says what is where in columns; this module decides the lanes (a
//! thread's own lane is its index; threads that share several scenes in a row
//! are drawn together for that stretch), turns it all into what the component
//! draws (path commands in pixels), and answers what the keyboard asks (which
//! place is next along a thread, which is nearest on the thread above). It
//! knows nothing of what a thread or a beat means and has no words of its
//! own: every string a person reads or hears comes from the app.
//!
//! The component reaches it through the `MapRuntime` global, which
//! `thread_map!` installs.

use std::fmt::Write as _;

/// How a stretch of a thread is drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SpanStyle {
    /// A solid line.
    Written,
    /// A dashed, dimmed line: meant, not there yet.
    Planned,
    /// A faded solid line: nothing has happened on it for too long.
    Overdue,
    /// A thin dashed line in a soft casing: still running, out of sight.
    Offstage,
    /// A short faded stub: the thread goes on past where the map stops.
    Continues,
}

/// A stretch of one thread, from one column to another. `lane` is `None` for
/// the lane the map chooses, or a lane to put it on regardless.
#[derive(Clone, Debug, PartialEq)]
pub struct Span {
    pub thread: usize,
    pub from: f32,
    pub to: f32,
    pub lane: Option<f32>,
    pub style: SpanStyle,
}

/// What a beat looks like.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BeatKind {
    /// A dot on the thread.
    Beat,
    /// A bar across the thread where it starts.
    Raised,
    /// A bar across the thread where it ends, kept.
    Paid,
    /// A bar set back from the thread's end, in the danger colour.
    Dropped,
}

/// A mark on one thread.
#[derive(Clone, Debug, PartialEq)]
pub struct Beat {
    pub id: String,
    pub thread: usize,
    pub at: f32,
    pub kind: BeatKind,
}

/// One scene that several threads pass through.
#[derive(Clone, Debug, PartialEq)]
pub struct SharedScene {
    pub id: String,
    pub at: f32,
    pub threads: Vec<usize>,
}

/// Somewhere the selection can rest: a beat, or a shared scene.
#[derive(Clone, Debug, PartialEq)]
pub struct Place {
    pub id: String,
    /// The threads it is on: one for a beat, several for a shared scene.
    pub threads: Vec<usize>,
    pub at: f32,
    /// The lane it is drawn on; for a shared scene, the first of its lanes.
    pub lane: f32,
    /// For a shared scene, the last of its lanes; otherwise the same as `lane`.
    pub lane_to: f32,
    /// `None` for a shared scene.
    pub beat: Option<BeatKind>,
}

/// Pixels per column and per lane, and where column 0, lane 0 is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Metrics {
    pub column: f32,
    pub lane: f32,
    pub left: f32,
    pub top: f32,
}

impl Metrics {
    pub fn x(&self, at: f32) -> f32 {
        self.left + at * self.column
    }

    pub fn y(&self, lane: f32) -> f32 {
        self.top + lane * self.lane
    }
}

/// How far apart threads are drawn while they run together, in lanes.
const TOGETHER: f32 = 0.5;

/// A stretch where some threads are drawn together: they share scenes in
/// consecutive columns.
#[derive(Clone, Debug, PartialEq)]
struct Together {
    threads: Vec<usize>,
    from: f32,
    to: f32,
}

/// Runs of two or more shared scenes between the same threads, in columns no
/// more than one apart.
fn together(shared: &[SharedScene]) -> Vec<Together> {
    let mut scenes: Vec<(Vec<usize>, f32)> = shared
        .iter()
        .map(|scene| {
            let mut threads = scene.threads.clone();
            threads.sort_unstable();
            threads.dedup();
            (threads, scene.at)
        })
        .filter(|(threads, _)| threads.len() > 1)
        .collect();
    scenes.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)));
    let mut runs: Vec<(Together, usize)> = Vec::new();
    for (threads, at) in scenes {
        match runs.last_mut() {
            Some((run, count)) if run.threads == threads && at - run.to <= 1.0 + f32::EPSILON => {
                run.to = at;
                *count += 1;
            }
            _ => runs.push((
                Together {
                    threads,
                    from: at,
                    to: at,
                },
                1,
            )),
        }
    }
    runs.into_iter()
        .filter(|(_, count)| *count > 1)
        .map(|(run, _)| run)
        .collect()
}

/// The lane a thread takes inside a stretch where it runs with others: the
/// first of them stays where it is and the rest line up under it.
fn lane_together(run: &Together, thread: usize) -> Option<f32> {
    let index = run.threads.iter().position(|&other| other == thread)?;
    Some(run.threads[0] as f32 + TOGETHER * index as f32)
}

/// The spans with every lane decided. A span the app gave a lane keeps it. The
/// others are on their thread's own lane (its index), except where the thread
/// runs together with others: there the span is cut, the middle piece is
/// moved beside them, and room is left on both sides for a bend at 45 degrees.
pub fn resolve(spans: &[Span], shared: &[SharedScene], metrics: Metrics) -> Vec<Span> {
    let runs = together(shared);
    let mut out = Vec::with_capacity(spans.len());
    for span in spans.iter().filter(|span| span.to >= span.from) {
        if span.lane.is_some() {
            out.push(span.clone());
            continue;
        }
        let home = span.thread as f32;
        let mut cursor = span.from;
        let mut moved: Vec<(f32, f32, f32)> = runs
            .iter()
            .filter_map(|run| {
                Some((
                    run.from.max(span.from),
                    run.to.min(span.to),
                    lane_together(run, span.thread)?,
                ))
            })
            .filter(|(from, to, lane)| from <= to && *lane != home)
            .collect();
        moved.sort_by(|a, b| a.0.total_cmp(&b.0));
        let first = out.len();
        for (from, to, lane) in moved {
            // As many columns as the bend is tall, so that it is drawn at 45 degrees.
            let bend = (lane - home).abs() * metrics.lane / metrics.column.max(1.0);
            let before = (from - bend).max(cursor);
            if before > cursor {
                out.push(Span {
                    thread: span.thread,
                    from: cursor,
                    to: before,
                    lane: Some(home),
                    style: span.style,
                });
            }
            out.push(Span {
                thread: span.thread,
                from,
                to,
                lane: Some(lane),
                style: span.style,
            });
            cursor = (to + bend).min(span.to);
        }
        if cursor < span.to || out.len() == first {
            out.push(Span {
                thread: span.thread,
                from: cursor,
                to: span.to,
                lane: Some(home),
                style: span.style,
            });
        }
    }
    out
}

/// The lane a thread is on at a column, from spans whose lanes are decided:
/// that of the span covering it, or of the nearest one, or the thread's own.
pub fn lane_at(resolved: &[Span], thread: usize, at: f32) -> f32 {
    let mut nearest: Option<(f32, f32)> = None;
    for span in resolved.iter().filter(|span| span.thread == thread) {
        let lane = span.lane.unwrap_or(thread as f32);
        if span.from <= at && at <= span.to {
            return lane;
        }
        let distance = (span.from - at).abs().min((span.to - at).abs());
        if nearest.is_none_or(|(best, _)| distance < best) {
            nearest = Some((distance, lane));
        }
    }
    nearest.map_or(thread as f32, |(_, lane)| lane)
}

/// Every place the selection can rest, with its lane: the beats, and the
/// shared scenes across the lanes of their threads at that column.
pub fn places(resolved: &[Span], beats: &[Beat], shared: &[SharedScene]) -> Vec<Place> {
    let mut out: Vec<Place> = beats
        .iter()
        .map(|beat| {
            let lane = lane_at(resolved, beat.thread, beat.at);
            Place {
                id: beat.id.clone(),
                threads: vec![beat.thread],
                at: beat.at,
                lane,
                lane_to: lane,
                beat: Some(beat.kind),
            }
        })
        .collect();
    for scene in shared.iter().filter(|scene| !scene.threads.is_empty()) {
        let lanes = scene
            .threads
            .iter()
            .map(|&thread| lane_at(resolved, thread, scene.at));
        let (first, last) = lanes.fold((f32::MAX, f32::MIN), |(first, last), lane| {
            (first.min(lane), last.max(lane))
        });
        let mut threads = scene.threads.clone();
        threads.sort_unstable();
        threads.dedup();
        out.push(Place {
            id: scene.id.clone(),
            threads,
            at: scene.at,
            lane: first,
            lane_to: last,
            beat: None,
        });
    }
    out
}

/// One stroke to draw: SVG path commands in pixels, and which stretch it is.
#[derive(Clone, Debug, PartialEq)]
pub struct Stroke {
    pub thread: usize,
    pub style: SpanStyle,
    pub commands: String,
    /// Whether the stroke starts where the thread starts (a round cap there)
    /// or carries on from the stretch before (a flat one, so that two dimmed
    /// stretches do not overlap into a darker blob).
    pub first: bool,
    /// Where the stroke ends, in pixels.
    pub end: (f32, f32),
    /// The corners of the stroke, in pixels.
    pub points: Vec<(f32, f32)>,
}

/// The strokes of every thread, from spans whose lanes are decided.
/// Consecutive stretches on different lanes are joined by a bend at 45
/// degrees, centred between them and as wide as it is tall; where the
/// stretches are too close for that, it is steeper.
pub fn strokes(resolved: &[Span], metrics: Metrics) -> Vec<Stroke> {
    let mut ordered: Vec<&Span> = resolved
        .iter()
        .filter(|span| span.to >= span.from)
        .collect();
    ordered.sort_by(|a, b| a.thread.cmp(&b.thread).then(a.from.total_cmp(&b.from)));
    let lane = |span: &Span| span.lane.unwrap_or(span.thread as f32);
    let mut out = Vec::with_capacity(ordered.len());
    let mut before: Option<&Span> = None;
    for span in ordered {
        let (start, end, y) = (
            metrics.x(span.from),
            metrics.x(span.to),
            metrics.y(lane(span)),
        );
        let joined = before.filter(|before| before.thread == span.thread);
        let mut points: Vec<(f32, f32)> = Vec::with_capacity(4);
        match joined {
            // The bend belongs to the later stretch, so it is drawn in its style.
            Some(before) if lane(before) != lane(span) => {
                let (from_x, from_y) = (metrics.x(before.to), metrics.y(lane(before)));
                let rise = (y - from_y).abs();
                let gap = (start - from_x).max(0.0);
                let run = rise.min(gap);
                let lead = (gap - run) / 2.0;
                points.push((from_x, from_y));
                if lead > 0.0 {
                    points.push((from_x + lead, from_y));
                }
                points.push((from_x + lead + run, y));
                if end > from_x + lead + run {
                    points.push((end, y));
                }
            }
            // The same lane: carry on from where the stretch before stopped, across any gap.
            Some(before) => points.extend([(metrics.x(before.to).min(start), y), (end, y)]),
            None => points.extend([(start, y), (end, y)]),
        }
        let mut commands = String::new();
        for (index, (x, y)) in points.iter().enumerate() {
            let _ = write!(
                commands,
                "{}{} {} {}",
                if index == 0 { "" } else { " " },
                if index == 0 { "M" } else { "L" },
                number(*x),
                number(*y)
            );
        }
        out.push(Stroke {
            thread: span.thread,
            style: span.style,
            commands,
            first: joined.is_none(),
            end: (end, y),
            points,
        });
        before = Some(span);
    }
    out
}

/// The thread drawn at a point, within `tolerance` pixels of one of its
/// strokes: what a click on a line, as against the space beside it, is on.
/// The nearest wins.
pub fn thread_at(strokes: &[Stroke], x: f32, y: f32, tolerance: f32) -> Option<usize> {
    let distance = |a: (f32, f32), b: (f32, f32)| {
        let (dx, dy) = (b.0 - a.0, b.1 - a.1);
        let length = dx * dx + dy * dy;
        let along = if length == 0.0 {
            0.0
        } else {
            (((x - a.0) * dx + (y - a.1) * dy) / length).clamp(0.0, 1.0)
        };
        ((x - a.0 - along * dx).powi(2) + (y - a.1 - along * dy).powi(2)).sqrt()
    };
    strokes
        .iter()
        .flat_map(|stroke| {
            stroke
                .points
                .windows(2)
                .map(move |pair| (distance(pair[0], pair[1]), stroke.thread))
        })
        .filter(|(distance, _)| *distance <= tolerance)
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .map(|(_, thread)| thread)
}

fn number(value: f32) -> String {
    // Whole and hundredth pixels: short commands that compare exactly in tests.
    let rounded = (value * 100.0).round() / 100.0;
    if rounded.fract() == 0.0 {
        format!("{}", rounded as i64)
    } else {
        format!("{rounded}")
    }
}

/// Which way the selection is asked to move.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    /// Along the thread, towards its start.
    Back,
    /// Along the thread, towards its end.
    Forward,
    /// To the first place of the thread.
    First,
    /// To the last place of the thread.
    Last,
    /// To the thread before (above).
    ThreadBefore,
    /// To the thread after (below).
    ThreadAfter,
}

/// Where the selection goes from the place `selected` (empty for none) on
/// `thread`: the place to select, if any, and the thread the selection is on.
///
/// Along a thread it stops at the ends. Between threads it wraps, and lands
/// on the place nearest in column to where it was; a thread with no places is
/// still a stop on the way, selected by itself. A shared scene that is on the
/// thread moved to stays selected. `at` is the column to stay near when no
/// place is selected.
pub fn step(
    places: &[Place],
    thread_count: usize,
    selected: &str,
    thread: usize,
    at: f32,
    step: Step,
) -> (Option<String>, usize) {
    if thread_count == 0 {
        return (None, 0);
    }
    let on = |thread: usize| {
        let mut list: Vec<&Place> = places
            .iter()
            .filter(|place| place.threads.contains(&thread))
            .collect();
        list.sort_by(|a, b| a.at.total_cmp(&b.at));
        list
    };
    let current = places.iter().find(|place| place.id == selected);
    // A shared scene reached along another thread keeps that thread; a stale number is put right.
    let thread = match current {
        Some(current) if !current.threads.contains(&thread) => current.threads[0],
        _ => thread.min(thread_count - 1),
    };
    let here = on(thread);
    let index = current.and_then(|current| here.iter().position(|place| place.id == current.id));
    let keep = || (current.map(|current| current.id.clone()), thread);
    let pick =
        |place: Option<&&Place>| place.map_or_else(keep, |place| (Some(place.id.clone()), thread));
    match step {
        Step::First => pick(here.first()),
        Step::Last => pick(here.last()),
        Step::Forward => match index {
            Some(index) => pick(here.get(index + 1)),
            None => pick(here.first()),
        },
        Step::Back => match index {
            Some(index) => pick(index.checked_sub(1).and_then(|index| here.get(index))),
            None => pick(here.last()),
        },
        Step::ThreadBefore | Step::ThreadAfter => {
            let other = if step == Step::ThreadAfter {
                (thread + 1) % thread_count
            } else {
                (thread + thread_count - 1) % thread_count
            };
            if let Some(current) = current.filter(|current| current.threads.contains(&other)) {
                return (Some(current.id.clone()), other);
            }
            let near = current.map_or(at, |current| current.at);
            let there = on(other);
            let nearest = there
                .iter()
                .min_by(|a, b| (a.at - near).abs().total_cmp(&(b.at - near).abs()));
            (nearest.map(|place| place.id.clone()), other)
        }
    }
}

/// The place of `thread` nearest to column `at`: what a click on the thread selects.
pub fn nearest(places: &[Place], thread: usize, at: f32) -> Option<&Place> {
    places
        .iter()
        .filter(|place| place.threads.contains(&thread))
        .min_by(|a, b| (a.at - at).abs().total_cmp(&(b.at - at).abs()))
}

/// The grid of the same marks: for every column and thread, in that order
/// (column 0 thread 0, column 0 thread 1, ...), the marks in that cell as
/// indexes: `(is a shared scene, its index among the beats or the shared
/// scenes)`, in the order they come in the column. A mark belongs to the
/// column it is nearest to; a shared scene is in the cell of every thread it
/// carries.
pub fn grid(
    beats: &[Beat],
    shared: &[SharedScene],
    columns: usize,
    threads: usize,
) -> Vec<Vec<(bool, usize)>> {
    let mut cells: Vec<Vec<(f32, bool, usize)>> = vec![Vec::new(); columns * threads];
    let column = |at: f32| (at.round().max(0.0) as usize).min(columns.saturating_sub(1));
    for (index, beat) in beats
        .iter()
        .enumerate()
        .filter(|(_, beat)| beat.thread < threads)
    {
        cells[column(beat.at) * threads + beat.thread].push((beat.at, false, index));
    }
    for (index, scene) in shared.iter().enumerate() {
        let mut on = scene.threads.clone();
        on.sort_unstable();
        on.dedup();
        for thread in on.into_iter().filter(|&thread| thread < threads) {
            cells[column(scene.at) * threads + thread].push((scene.at, true, index));
        }
    }
    cells
        .into_iter()
        .map(|mut cell| {
            cell.sort_by(|a, b| a.0.total_cmp(&b.0));
            cell.into_iter()
                .map(|(_, shared, index)| (shared, index))
                .collect()
        })
        .collect()
}

/// Installs the runtime of `ThreadMap` on a window: `window.install_thread_map()`.
///
/// Call it once for the window type, next to `shell_window!`, in a module
/// where the window's generated types are in scope. The app's root `.slint`
/// file has to export `MapRuntime` and the structs and enums it names:
/// `MapThread`, `MapSpan`, `MapBeat`, `MapSharedScene`, `MapStroke`,
/// `MapPlace`, `MapLayout`, `MapMove`, `MapGridCell`, `MapSpanStyle` and
/// `MapBeatKind`.
#[macro_export]
macro_rules! thread_map {
    ($window:ty) => {
        impl $window {
            /// Installs the runtime of `ThreadMap`.
            pub fn install_thread_map(&self) {
                use $crate::slint::{ComponentHandle as _, Model as _, ModelRc, VecModel};
                use $crate::threadmap as map;
                fn places(model: &ModelRc<MapPlace>) -> Vec<map::Place> {
                    model
                        .iter()
                        .map(|place| map::Place {
                            id: place.id.to_string(),
                            threads: place
                                .threads
                                .iter()
                                .map(|thread| thread.max(0) as usize)
                                .collect(),
                            at: place.at,
                            lane: 0.0,
                            lane_to: 0.0,
                            beat: None,
                        })
                        .collect()
                }
                let runtime = self.global::<MapRuntime>();
                runtime.on_layout(|spans, beats, shared, column, lane, left, top| {
                    let metrics = map::Metrics {
                        column,
                        lane,
                        left,
                        top,
                    };
                    let spans: Vec<map::Span> = spans
                        .iter()
                        .map(|span| map::Span {
                            thread: span.thread.max(0) as usize,
                            from: span.from,
                            to: span.to,
                            lane: span.fixed.then_some(span.lane),
                            style: match span.style {
                                MapSpanStyle::Written => map::SpanStyle::Written,
                                MapSpanStyle::Planned => map::SpanStyle::Planned,
                                MapSpanStyle::Overdue => map::SpanStyle::Overdue,
                                MapSpanStyle::Offstage => map::SpanStyle::Offstage,
                                MapSpanStyle::Continues => map::SpanStyle::Continues,
                            },
                        })
                        .collect();
                    let beats: Vec<MapBeat> = beats.iter().collect();
                    let shared: Vec<MapSharedScene> = shared.iter().collect();
                    let marks: Vec<map::Beat> = beats
                        .iter()
                        .map(|beat| map::Beat {
                            id: beat.id.to_string(),
                            thread: beat.thread.max(0) as usize,
                            at: beat.at,
                            kind: match beat.kind {
                                MapBeatKind::Beat => map::BeatKind::Beat,
                                MapBeatKind::Raised => map::BeatKind::Raised,
                                MapBeatKind::Paid => map::BeatKind::Paid,
                                MapBeatKind::Dropped => map::BeatKind::Dropped,
                            },
                        })
                        .collect();
                    let scenes: Vec<map::SharedScene> = shared
                        .iter()
                        .map(|scene| map::SharedScene {
                            id: scene.id.to_string(),
                            at: scene.at,
                            threads: scene
                                .threads
                                .iter()
                                .map(|thread| thread.max(0) as usize)
                                .collect(),
                        })
                        .collect();
                    let resolved = map::resolve(&spans, &scenes, metrics);
                    let strokes: Vec<MapStroke> = map::strokes(&resolved, metrics)
                        .into_iter()
                        .map(|stroke| MapStroke {
                            thread: stroke.thread as i32,
                            commands: stroke.commands.into(),
                            style: match stroke.style {
                                map::SpanStyle::Written => MapSpanStyle::Written,
                                map::SpanStyle::Planned => MapSpanStyle::Planned,
                                map::SpanStyle::Overdue => MapSpanStyle::Overdue,
                                map::SpanStyle::Offstage => MapSpanStyle::Offstage,
                                map::SpanStyle::Continues => MapSpanStyle::Continues,
                            },
                            first: stroke.first,
                            end_x: stroke.end.0,
                            end_y: stroke.end.1,
                        })
                        .collect();
                    // The marks come back in the order given: the beats, then the shared scenes.
                    let places: Vec<MapPlace> = map::places(&resolved, &marks, &scenes)
                        .into_iter()
                        .enumerate()
                        .map(|(index, place)| {
                            let beat = beats.get(index).filter(|_| place.beat.is_some());
                            let scene = index.checked_sub(beats.len()).and_then(|index| {
                                shared
                                    .iter()
                                    .filter(|scene| scene.threads.row_count() > 0)
                                    .nth(index)
                            });
                            MapPlace {
                                id: place.id.into(),
                                threads: ModelRc::new(VecModel::from(
                                    place
                                        .threads
                                        .iter()
                                        .map(|&thread| thread as i32)
                                        .collect::<Vec<_>>(),
                                )),
                                at: place.at,
                                shared: place.beat.is_none(),
                                kind: beat.map_or(MapBeatKind::Beat, |beat| beat.kind),
                                planned: beat.is_some_and(|beat| beat.planned),
                                x: metrics.x(place.at),
                                y: metrics.y(place.lane),
                                bottom: metrics.y(place.lane_to),
                                label: beat
                                    .map(|beat| beat.label.clone())
                                    .or_else(|| scene.map(|scene| scene.label.clone()))
                                    .unwrap_or_default(),
                            }
                        })
                        .collect();
                    MapLayout {
                        strokes: ModelRc::new(VecModel::from(strokes)),
                        places: ModelRc::new(VecModel::from(places)),
                    }
                });
                runtime.on_step(|model, thread_count, selected, thread, at, direction| {
                    let way = match direction {
                        0 => map::Step::Back,
                        1 => map::Step::Forward,
                        2 => map::Step::First,
                        3 => map::Step::Last,
                        4 => map::Step::ThreadBefore,
                        _ => map::Step::ThreadAfter,
                    };
                    let (id, thread) = map::step(
                        &places(&model),
                        thread_count.max(0) as usize,
                        &selected,
                        thread.max(0) as usize,
                        at,
                        way,
                    );
                    MapMove {
                        id: id.unwrap_or_default().into(),
                        thread: thread as i32,
                    }
                });
                runtime.on_nearest(|model, thread, at| {
                    map::nearest(&places(&model), thread.max(0) as usize, at)
                        .map(|place| place.id.clone())
                        .unwrap_or_default()
                        .into()
                });
                runtime.on_thread_places(|model, thread| {
                    let mut on: Vec<MapPlace> = model
                        .iter()
                        .filter(|place| place.threads.iter().any(|other| other == thread))
                        .collect();
                    on.sort_by(|a, b| a.at.total_cmp(&b.at));
                    ModelRc::new(VecModel::from(on))
                });
                runtime.on_place(|model, id| {
                    model
                        .iter()
                        .find(|place| place.id == id)
                        .unwrap_or_default()
                });
                runtime
                    .on_place_on(|place, thread| place.threads.iter().any(|other| other == thread));
                runtime.on_first_place(|model| model.iter().next().unwrap_or_default());
                runtime.on_thread_at(|strokes, x, y, tolerance| {
                    // The strokes come back as their commands: "M x y L x y ...".
                    let strokes: Vec<map::Stroke> = strokes
                        .iter()
                        .map(|stroke| {
                            let numbers: Vec<f32> = stroke
                                .commands
                                .split_whitespace()
                                .filter_map(|part| part.parse().ok())
                                .collect();
                            map::Stroke {
                                thread: stroke.thread.max(0) as usize,
                                style: map::SpanStyle::Written,
                                commands: String::new(),
                                first: stroke.first,
                                end: (stroke.end_x, stroke.end_y),
                                points: numbers
                                    .chunks_exact(2)
                                    .map(|pair| (pair[0], pair[1]))
                                    .collect(),
                            }
                        })
                        .collect();
                    map::thread_at(&strokes, x, y, tolerance).map_or(-1, |thread| thread as i32)
                });
                let build_grid = |spans: &[MapSpan],
                                  beats: &ModelRc<MapBeat>,
                                  shared: &ModelRc<MapSharedScene>,
                                  columns: i32,
                                  threads: i32|
                 -> ModelRc<MapGridCell> {
                    let beats: Vec<MapBeat> = beats.iter().collect();
                    let shared: Vec<MapSharedScene> = shared.iter().collect();
                    let marks: Vec<map::Beat> = beats
                        .iter()
                        .map(|beat| map::Beat {
                            id: beat.id.to_string(),
                            thread: beat.thread.max(0) as usize,
                            at: beat.at,
                            kind: map::BeatKind::Beat,
                        })
                        .collect();
                    let scenes: Vec<map::SharedScene> = shared
                        .iter()
                        .map(|scene| map::SharedScene {
                            id: scene.id.to_string(),
                            at: scene.at,
                            threads: scene
                                .threads
                                .iter()
                                .map(|thread| thread.max(0) as usize)
                                .collect(),
                        })
                        .collect();
                    let cols = columns.max(0) as usize;
                    let thr = threads.max(0) as usize;
                    let cells: Vec<MapGridCell> = map::grid(&marks, &scenes, cols, thr)
                        .into_iter()
                        .enumerate()
                        .map(|(cell_idx, cell)| {
                            let col = if thr > 0 {
                                (cell_idx / thr) as f32
                            } else {
                                0.0
                            };
                            let thread_id = if thr > 0 { (cell_idx % thr) as i32 } else { -1 };
                            let part = |&(is_shared, index): &(bool, usize)| -> (
                                String,
                                String,
                                String,
                                bool,
                                &'static str,
                                MapTone,
                            ) {
                                if is_shared {
                                    let scene = &shared[index];
                                    (
                                        scene.id.to_string(),
                                        if scene.text.is_empty() {
                                            scene.label.to_string()
                                        } else {
                                            scene.text.to_string()
                                        },
                                        scene.label.to_string(),
                                        false,
                                        "",
                                        MapTone::Neutral,
                                    )
                                } else {
                                    let beat = &beats[index];
                                    let (badge, tone) = match beat.kind {
                                        MapBeatKind::Paid => ("Paid", MapTone::Success),
                                        MapBeatKind::Dropped => ("Dropped", MapTone::Danger),
                                        MapBeatKind::Raised => ("Opens", MapTone::Neutral),
                                        MapBeatKind::Beat => ("", MapTone::Neutral),
                                    };
                                    (
                                        beat.id.to_string(),
                                        if beat.text.is_empty() {
                                            beat.label.to_string()
                                        } else {
                                            beat.text.to_string()
                                        },
                                        beat.label.to_string(),
                                        beat.planned,
                                        badge,
                                        tone,
                                    )
                                }
                            };
                            let parts: Vec<(String, String, String, bool, &'static str, MapTone)> =
                                cell.iter().map(part).collect();
                            let (badge, badge_tone) = parts
                                .iter()
                                .find(|p| !p.4.is_empty())
                                .map_or(("", MapTone::Neutral), |p| (p.4, p.5));
                            let offstage = parts.is_empty()
                                && spans.iter().any(|span| {
                                    span.thread == thread_id
                                        && span.style == MapSpanStyle::Offstage
                                        && span.from <= col
                                        && col <= span.to
                                });
                            MapGridCell {
                                ids: ModelRc::new(VecModel::from(
                                    parts
                                        .iter()
                                        .map(|part| {
                                            $crate::slint::SharedString::from(part.0.as_str())
                                        })
                                        .collect::<Vec<_>>(),
                                )),
                                text: parts
                                    .iter()
                                    .map(|part| part.1.as_str())
                                    .collect::<Vec<_>>()
                                    .join("\n")
                                    .into(),
                                label: parts
                                    .iter()
                                    .map(|part| part.2.as_str())
                                    .collect::<Vec<_>>()
                                    .join(". ")
                                    .into(),
                                shared: cell.iter().any(|(is_shared, _)| *is_shared),
                                planned: !parts.is_empty() && parts.iter().all(|part| part.3),
                                offstage,
                                badge: badge.into(),
                                badge_tone,
                            }
                        })
                        .collect();
                    ModelRc::new(VecModel::from(cells))
                };
                let build_grid_spans = build_grid;
                runtime.on_grid(move |beats, shared, columns, threads| {
                    build_grid(&[], &beats, &shared, columns, threads)
                });
                runtime.on_grid_spans(move |spans, beats, shared, columns, threads| {
                    let span_vec: Vec<MapSpan> = spans.iter().collect();
                    build_grid_spans(&span_vec, &beats, &shared, columns, threads)
                });
                runtime.on_cell_of(|beats, shared, columns, threads, id| {
                    // The cell a mark is in, as column * threads + thread; -1 when it is nowhere.
                    let column = |at: f32| (at.round().max(0.0) as i32).min(columns - 1);
                    if let Some(beat) = beats.iter().find(|beat| beat.id == id) {
                        return if beat.thread >= 0 && beat.thread < threads && columns > 0 {
                            column(beat.at) * threads + beat.thread
                        } else {
                            -1
                        };
                    }
                    match shared.iter().find(|scene| scene.id == id) {
                        Some(scene) if columns > 0 => scene
                            .threads
                            .iter()
                            .filter(|thread| *thread >= 0 && *thread < threads)
                            .min()
                            .map_or(-1, |thread| column(scene.at) * threads + thread),
                        _ => -1,
                    }
                });
                runtime.on_transfer(|text| $crate::slint::DataTransfer::from(text));
                runtime.on_transfer_text(|data| data.plain_text().unwrap_or_default());
                runtime.on_thread_index(|threads, id| {
                    threads
                        .iter()
                        .position(|thread| thread.id == id)
                        .map_or(-1, |index| index as i32)
                });
            }
        }
    };
}

#[cfg(test)]
mod tests {
    use super::*;

    // The design's grid: 34 px a chapter, 70 px a thread.
    const GRID: Metrics = Metrics {
        column: 34.0,
        lane: 70.0,
        left: 48.0,
        top: 110.0,
    };

    fn span(thread: usize, from: f32, to: f32, style: SpanStyle) -> Span {
        Span {
            thread,
            from,
            to,
            lane: None,
            style,
        }
    }

    fn on(thread: usize, from: f32, to: f32, lane: f32) -> Span {
        Span {
            thread,
            from,
            to,
            lane: Some(lane),
            style: SpanStyle::Written,
        }
    }

    fn scene(id: &str, at: f32, threads: &[usize]) -> SharedScene {
        SharedScene {
            id: id.into(),
            at,
            threads: threads.to_vec(),
        }
    }

    fn beat(id: &str, thread: usize, at: f32) -> Beat {
        Beat {
            id: id.into(),
            thread,
            at,
            kind: BeatKind::Beat,
        }
    }

    #[test]
    fn a_straight_thread_and_its_planned_stretch() {
        let resolved = resolve(
            &[
                span(0, 15.0, 21.0, SpanStyle::Planned),
                span(0, 0.0, 15.0, SpanStyle::Written),
            ],
            &[],
            GRID,
        );
        let drawn = strokes(&resolved, GRID);
        assert_eq!(drawn.len(), 2);
        assert_eq!(
            (drawn[0].commands.as_str(), drawn[0].style, drawn[0].first),
            ("M 48 110 L 558 110", SpanStyle::Written, true)
        );
        assert_eq!(
            (drawn[1].commands.as_str(), drawn[1].style, drawn[1].first),
            ("M 558 110 L 762 110", SpanStyle::Planned, false)
        );
    }

    #[test]
    fn a_bend_is_at_45_degrees_where_there_is_room() {
        let up = 1.0 - 34.0 / 70.0;
        let drawn = strokes(
            &[
                on(1, 1.0, 8.0, 1.0),
                on(1, 9.0, 12.0, up),
                on(1, 13.0, 15.0, 1.0),
            ],
            GRID,
        );
        assert_eq!(drawn[0].commands, "M 82 180 L 320 180");
        assert_eq!(
            drawn[1].commands, "M 320 180 L 354 146 L 456 146",
            "one column across, one column up, as in the design"
        );
        assert_eq!(drawn[2].commands, "M 456 146 L 490 180 L 558 180");
        // With more room than the bend needs, it sits in the middle of the gap.
        let wide = strokes(&[on(0, 0.0, 2.0, 0.0), on(0, 5.0, 6.0, up - 1.0)], GRID);
        assert_eq!(wide[1].commands, "M 116 110 L 150 110 L 184 76 L 252 76");
        // With none, it is steeper and starts at once.
        let tight = strokes(&[on(0, 0.0, 2.0, 0.0), on(0, 2.0, 4.0, 1.0)], GRID);
        assert_eq!(tight[1].commands, "M 116 110 L 116 180 L 184 180");
    }

    #[test]
    fn a_point_is_on_a_thread_only_near_its_line() {
        let up = 1.0 - 34.0 / 70.0;
        let drawn = strokes(
            &[
                on(1, 1.0, 8.0, 1.0),
                on(1, 9.0, 12.0, up),
                on(0, 0.0, 4.0, 0.0),
            ],
            GRID,
        );
        assert_eq!(
            thread_at(&drawn, 200.0, 183.0, 9.0),
            Some(1),
            "on the straight part"
        );
        assert_eq!(thread_at(&drawn, 337.0, 163.0, 9.0), Some(1), "on the bend");
        assert_eq!(
            thread_at(&drawn, 337.0, 185.0, 9.0),
            None,
            "under the bend, where the lane would be"
        );
        assert_eq!(
            thread_at(&drawn, 600.0, 146.0, 9.0),
            None,
            "past the end of the line"
        );
        assert_eq!(thread_at(&drawn, 100.0, 112.0, 9.0), Some(0));
        assert_eq!(
            thread_at(&drawn, 100.0, 145.0, 9.0),
            None,
            "between two lines"
        );
    }

    #[test]
    fn threads_do_not_join_each_other() {
        let drawn = strokes(
            &resolve(
                &[
                    span(0, 0.0, 4.0, SpanStyle::Written),
                    span(1, 5.0, 8.0, SpanStyle::Written),
                ],
                &[],
                GRID,
            ),
            GRID,
        );
        assert!(drawn.iter().all(|stroke| stroke.first));
        assert_eq!(drawn[1].commands, "M 218 180 L 320 180");
    }

    #[test]
    fn one_shared_scene_leaves_the_threads_on_their_own_lanes() {
        let shared = [scene("vote", 14.0, &[3, 4])];
        let resolved = resolve(
            &[
                span(3, 5.0, 14.0, SpanStyle::Written),
                span(4, 10.0, 15.0, SpanStyle::Written),
            ],
            &shared,
            GRID,
        );
        assert_eq!(resolved.len(), 2);
        assert!(
            resolved
                .iter()
                .all(|span| span.lane == Some(span.thread as f32))
        );
        let all = places(&resolved, &[], &shared);
        assert_eq!(
            (all[0].lane, all[0].lane_to, all[0].threads.clone()),
            (3.0, 4.0, vec![3, 4]),
            "the scene reaches across both"
        );
    }

    #[test]
    fn threads_that_share_scenes_in_a_row_run_together() {
        // Chapters 10 to 13 are shared by threads 0 and 1.
        let shared = [
            scene("a", 9.0, &[0, 1]),
            scene("b", 10.0, &[1, 0]),
            scene("c", 11.0, &[0, 1]),
            scene("d", 12.0, &[0, 1]),
            scene("alone", 20.0, &[0, 1]),
        ];
        let spans = [
            span(0, 0.0, 15.0, SpanStyle::Written),
            span(1, 1.0, 15.0, SpanStyle::Written),
        ];
        let resolved = resolve(&spans, &shared, GRID);
        // The first of them stays where it is.
        assert_eq!(resolved.iter().filter(|span| span.thread == 0).count(), 1);
        // The other comes up beside it for those chapters, with room for the bends.
        let second: Vec<(f32, f32, f32)> = resolved
            .iter()
            .filter(|span| span.thread == 1)
            .map(|span| (span.from, span.to, span.lane.unwrap()))
            .collect();
        let bend = 0.5 * 70.0 / 34.0;
        assert_eq!(second.len(), 3);
        assert_eq!(second[0], (1.0, 9.0 - bend, 1.0));
        assert_eq!(second[1], (9.0, 12.0, 0.5));
        assert_eq!(second[2], (12.0 + bend, 15.0, 1.0));
        let drawn = strokes(&resolved, GRID);
        let together = drawn
            .iter()
            .find(|stroke| stroke.thread == 1 && stroke.commands.contains("145"))
            .expect("the stretch beside the first thread");
        assert_eq!(together.commands, "M 319 180 L 354 145 L 456 145");
        // A shared scene in the run is short; the one on its own is not moved.
        let all = places(&resolved, &[], &shared);
        let by_id = |id: &str| all.iter().find(|place| place.id == id).unwrap();
        assert_eq!((by_id("c").lane, by_id("c").lane_to), (0.0, 0.5));
        assert_eq!((by_id("alone").lane, by_id("alone").lane_to), (0.0, 1.0));
        // A beat on the moved stretch is on it.
        let beats = [beat("x", 1, 10.5), beat("y", 1, 3.0)];
        let all = places(&resolved, &beats, &[]);
        assert_eq!((all[0].lane, all[1].lane), (0.5, 1.0));
    }

    #[test]
    fn a_thread_that_starts_inside_the_shared_stretch_is_drawn_beside_from_its_start() {
        let shared = [scene("a", 4.0, &[0, 2]), scene("b", 5.0, &[0, 2])];
        let resolved = resolve(
            &[
                span(0, 0.0, 9.0, SpanStyle::Written),
                span(2, 4.0, 9.0, SpanStyle::Written),
            ],
            &shared,
            GRID,
        );
        let third: Vec<(f32, f32, f32)> = resolved
            .iter()
            .filter(|span| span.thread == 2)
            .map(|span| (span.from, span.to, span.lane.unwrap()))
            .collect();
        assert_eq!(third[0], (4.0, 5.0, 0.5));
        assert_eq!(third.last().unwrap().2, 2.0, "and goes home afterwards");
        // A span the app put on a lane is left alone.
        let fixed = resolve(&[on(2, 4.0, 9.0, 7.0)], &shared, GRID);
        assert_eq!(fixed, [on(2, 4.0, 9.0, 7.0)]);
    }

    #[test]
    fn the_grid_puts_every_mark_in_the_cell_of_its_column_and_thread() {
        let beats = [
            beat("a", 0, 0.0),
            beat("b", 1, 2.4),
            beat("c", 1, 1.6),
            beat("late", 0, 9.0),
            beat("stray", 7, 1.0),
        ];
        let shared = [scene("s", 2.0, &[1, 0])];
        let cells = grid(&beats, &shared, 3, 2);
        assert_eq!(cells.len(), 6);
        assert_eq!(cells[0], [(false, 0)], "column 0, thread 0");
        assert!(cells[1].is_empty() && cells[2].is_empty() && cells[3].is_empty());
        // Column 2: the shared scene is in both threads' cells; thread 1 also has two beats,
        // in the order they come.
        assert_eq!(
            cells[4],
            [(true, 0), (false, 3)],
            "a mark past the last column is in the last"
        );
        assert_eq!(cells[5], [(false, 2), (true, 0), (false, 1)]);
    }

    #[test]
    fn stepping_along_a_thread_and_between_threads() {
        let place = |id: &str, threads: &[usize], at: f32| Place {
            id: id.into(),
            threads: threads.to_vec(),
            at,
            lane: threads[0] as f32,
            lane_to: *threads.last().unwrap() as f32,
            beat: (threads.len() == 1).then_some(BeatKind::Beat),
        };
        let all = [
            place("a1", &[0], 3.0),
            place("a2", &[0], 6.0),
            place("scene", &[0, 1], 11.0),
            place("b1", &[1], 4.0),
            place("d1", &[3], 10.0),
        ];
        let go =
            |selected: &str, thread: usize, way: Step| step(&all, 4, selected, thread, 0.0, way);
        let at = |id: &str, thread: usize| (Some(id.to_owned()), thread);
        assert_eq!(
            go("", 0, Step::Forward),
            at("a1", 0),
            "nothing selected: the thread's first place"
        );
        assert_eq!(go("a1", 0, Step::Forward), at("a2", 0));
        assert_eq!(go("a2", 0, Step::Forward), at("scene", 0));
        assert_eq!(
            go("scene", 0, Step::Forward),
            at("scene", 0),
            "the end of the thread"
        );
        assert_eq!(go("a1", 0, Step::Back), at("a1", 0));
        assert_eq!(go("a2", 0, Step::Last), at("scene", 0));
        assert_eq!(go("scene", 0, Step::First), at("a1", 0));
        // A shared scene is on both threads: moving to the other keeps it, then that thread is followed.
        assert_eq!(go("scene", 0, Step::ThreadAfter), at("scene", 1));
        assert_eq!(go("scene", 1, Step::Back), at("b1", 1));
        assert_eq!(
            go("a1", 0, Step::ThreadAfter),
            at("b1", 1),
            "the nearest place on the next thread"
        );
        // A thread with nothing on it is still a thread to be on.
        assert_eq!(go("b1", 1, Step::ThreadAfter), (None, 2));
        assert_eq!(go("", 2, Step::Forward), (None, 2), "and Right stays on it");
        assert_eq!(step(&all, 4, "", 2, 9.0, Step::ThreadAfter), at("d1", 3));
        assert_eq!(
            step(&all, 4, "", 2, 5.0, Step::ThreadBefore),
            at("b1", 1),
            "nearest to the column it came from"
        );
        assert_eq!(
            go("d1", 3, Step::ThreadAfter),
            at("scene", 0),
            "after the last thread comes the first"
        );
        assert_eq!(go("a1", 0, Step::ThreadBefore), at("d1", 3));
        // A stale thread number is put right from the place.
        assert_eq!(go("b1", 3, Step::Forward), at("scene", 1));
        assert_eq!(
            nearest(&all, 0, 5.2).map(|place| place.id.as_str()),
            Some("a2")
        );
        assert_eq!(nearest(&all, 2, 5.0), None);
        assert_eq!(step(&[], 0, "", 0, 0.0, Step::Forward), (None, 0));
    }
}
