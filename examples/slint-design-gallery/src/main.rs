//! Visual showcase of the jethaforge Slint design system (all shared components,
//! icons, tokens, Story Lines ThreadMap & ThreadGrid, and Translator Kit view)
//! in both Dark and Light themes.
//!
//! Options:
//! - `--light`: start in Light theme (default is Dark).
//! - `--tab <components|map|grid|kit>`: initial view tab.
//! - `--popover`: open the inline offer popover on startup.
//! - `--screenshot <file.png>`: snapshot the window and exit.

use std::time::Duration;

use slint::ComponentHandle;
use tools_frontend_slint::{ShellWindow, ThemeName};

slint::include_modules!();
tools_frontend_slint::shell_window!(GalleryWindow);
tools_frontend_slint::thread_map!(GalleryWindow);

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args().skip(1);
    let (mut light, mut tab, mut popover, mut screenshot) =
        (false, "components".to_string(), false, None);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--light" => light = true,
            "--tab" => {
                if let Some(t) = args.next() {
                    tab = t;
                }
            }
            "--popover" => popover = true,
            "--screenshot" => screenshot = args.next(),
            other => eprintln!("ignoring unknown argument {other}"),
        }
    }

    let window = GalleryWindow::new()?;
    window.install_runtime();
    window.install_thread_map();
    let theme = if light {
        ThemeName::Light
    } else {
        ThemeName::Dark
    };
    window.set_theme(theme);
    let diff = tools_frontend_slint::marks::inline_diff_styled(
        "The old pilot watched the harbour bell swing twice before dawn.",
        "Teodor Hale watched the drowned bell toll twice before low tide.",
        theme.palette(),
    );
    window.set_styled_diff(diff);
    window.set_current_nav(tab.into());
    window.set_popover_open(popover);
    let weak_toggle = window.as_weak();
    window.on_toggle_theme(move || {
        let Some(window) = weak_toggle.upgrade() else {
            return;
        };
        let next = window.theme().toggled();
        window.set_theme(next);
        let diff = tools_frontend_slint::marks::inline_diff_styled(
            "The old pilot watched the harbour bell swing twice before dawn.",
            "Teodor Hale watched the drowned bell toll twice before low tide.",
            next.palette(),
        );
        window.set_styled_diff(diff);
    });
    window.show()?;
    window
        .window()
        .set_size(slint::LogicalSize::new(1440.0, 900.0));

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
    window.run()?;
    Ok(())
}
