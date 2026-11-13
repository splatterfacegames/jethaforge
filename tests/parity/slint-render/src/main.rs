//! Renders each parity scenario in both themes with the real Slint renderer
//! (winit + Skia) and writes `<out>/<id>-<theme>.png`.
//!
//! Run under a display server; headless boxes use Xvfb:
//! `xvfb-run -s "-screen 0 1920x1080x24" cargo run -p tools-frontend-slint-parity -- --out renders/slint`

use std::{cell::RefCell, collections::VecDeque, path::PathBuf, rc::Rc, time::Duration};

use serde::Deserialize;
use slint::ComponentHandle;
use tools_frontend_slint::{ShellWindow, ThemeName};

slint::include_modules!();
tools_frontend_slint::shell_window!(Harness);


#[derive(Deserialize)]
struct Catalog {
    scenarios: Vec<Scenario>,
}

#[derive(Deserialize, Clone)]
struct Scenario {
    id: String,
    width: u32,
    height: u32,
}

fn main() {
    let mut args = std::env::args().skip(1);
    let mut out = PathBuf::from("renders/slint");
    let mut only: Option<String> = None;
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--out" => out = args.next().expect("--out DIR").into(),
            "--only" => only = args.next(),
            other => panic!("unknown argument {other}"),
        }
    }
    std::fs::create_dir_all(&out).unwrap();
    let catalog: Catalog = serde_json::from_str(include_str!("../../scenarios.json")).unwrap();
    let jobs: VecDeque<(Scenario, ThemeName)> = catalog
        .scenarios
        .into_iter()
        .filter(|s| only.as_ref().is_none_or(|id| &s.id == id))
        .flat_map(|s| ThemeName::ALL.map(|theme| (s.clone(), theme)))
        .collect();

    let window = Harness::new().unwrap();
    window.install_runtime();
    let jobs = Rc::new(RefCell::new(jobs));
    let weak = window.as_weak();
    // One job per tick: apply, let the window resize and paint, then snapshot.
    let step = Rc::new(RefCell::new(None::<Box<dyn Fn()>>));
    let step_inner = step.clone();
    *step.borrow_mut() = Some(Box::new(move || {
        let window = weak.unwrap();
        let Some((scenario, theme)) = jobs.borrow_mut().pop_front() else {
            slint::quit_event_loop().unwrap();
            return;
        };
        window.set_theme(theme);
        window.set_scenario(scenario.id.as_str().into());
        window.window().set_size(slint::LogicalSize::new(scenario.width as f32, scenario.height as f32));
        let weak = window.as_weak();
        let out = out.clone();
        let step = step_inner.clone();
        slint::Timer::single_shot(Duration::from_millis(250), move || {
            let window = weak.unwrap();
            let snapshot = window.window().take_snapshot().expect("take_snapshot");
            let path = out.join(format!("{}-{}.png", scenario.id, theme.as_str()));
            if (snapshot.width(), snapshot.height()) != (scenario.width, scenario.height) {
                // The content's minimum size wins over the requested size; the report flags it.
                eprintln!("{}: rendered {}x{}, requested {}x{}", scenario.id, snapshot.width(), snapshot.height(), scenario.width, scenario.height);
            }
            write_png(&path, snapshot.width(), snapshot.height(), snapshot.as_bytes());
            println!("{}", path.display());
            (step.borrow().as_ref().unwrap())();
        });
    }));
    let start = step.clone();
    slint::Timer::single_shot(Duration::from_millis(100), move || (start.borrow().as_ref().unwrap())());
    window.run().unwrap();
}

fn write_png(path: &std::path::Path, width: u32, height: u32, rgba: &[u8]) {
    let file = std::io::BufWriter::new(std::fs::File::create(path).unwrap());
    let mut encoder = png::Encoder::new(file, width, height);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    encoder.write_header().unwrap().write_image_data(rgba).unwrap();
}
