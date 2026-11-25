//! Example: the shell's `ThreadMap` drawing the Story Lines design's sample
//! story. The story is in `ui/app.slint`; nothing is computed here.
//!
//! Options:
//! - `--light`: the light theme (the design is dark, so dark is the default).
//! - `--zoom <factor>`: scale the map.
//! - `--grid`: start in the grid view.
//! - `--select <id>`: start with a beat or shared scene selected.
//! - `--screenshot <file.png>`: write a picture of the window and quit.
//! - `--hold <seconds>`: quit after that long.

use std::time::Duration;

use slint::ComponentHandle;

slint::include_modules!();
tools_frontend_slint::thread_map!(AppWindow);

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args().skip(1);
    let (mut light, mut grid, mut zoom, mut select, mut screenshot, mut hold) =
        (false, false, 1.0f32, None, None, None);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--light" => light = true,
            "--grid" => grid = true,
            "--zoom" => {
                zoom = args
                    .next()
                    .and_then(|value| value.parse().ok())
                    .unwrap_or(zoom)
            }
            "--select" => select = args.next(),
            "--screenshot" => screenshot = args.next(),
            "--hold" => hold = args.next().and_then(|value| value.parse::<u64>().ok()),
            other => eprintln!("ignoring unknown argument {other}"),
        }
    }

    let window = AppWindow::new()?;
    window.install_thread_map();
    window.global::<Theme>().set_dark(!light);
    window.set_zoom(zoom);
    window.set_grid_view(grid);
    if let Some(id) = select {
        window.set_selected(id.into());
    }
    window.show()?;

    if let Some(path) = screenshot {
        let weak = window.as_weak();
        slint::Timer::single_shot(Duration::from_millis(600), move || {
            let Some(window) = weak.upgrade() else { return };
            let saved = (|| -> Result<(), Box<dyn std::error::Error>> {
                let snapshot = window.window().take_snapshot()?;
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
            })();
            if let Err(error) = saved {
                eprintln!("could not write {path}: {error}");
            }
            let _ = slint::quit_event_loop();
        });
    }
    if let Some(seconds) = hold {
        slint::Timer::single_shot(Duration::from_secs(seconds), || {
            let _ = slint::quit_event_loop();
        });
    }
    window.run()?;
    Ok(())
}
