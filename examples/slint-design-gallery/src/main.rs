//! Visual showcase of the jethaforge Slint design system (all shared components,
//! icons, tokens, Story Lines ThreadMap & ThreadGrid, and Translator Kit view)
//! in both Dark and Light themes.
//!
//! Options:
//! - `--light`: start in Light theme (default is Dark).
//! - `--tab <components|map|grid|kit>`: initial view tab.
//! - `--popover`: open the inline offer popover on startup.
//! - `--screenshot <file.png>`: snapshot the window and exit.

use std::{cell::RefCell, rc::Rc, time::Duration};

use slint::ComponentHandle;
use tools_frontend_slint::{ShellWindow, ThemeName};

slint::include_modules!();
tools_frontend_slint::shell_window!(GalleryWindow);
tools_frontend_slint::thread_map!(GalleryWindow);

const DIFF_BEFORE: &str = "The old pilot watched the harbour bell swing twice before dawn.";
const DIFF_AFTER: &str = "Teodor Hale watched the drowned bell toll twice before low tide.";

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
    window.set_styled_diff(tools_frontend_slint::marks::inline_diff_styled(
        DIFF_BEFORE,
        DIFF_AFTER,
        theme.palette(),
    ));
    window.set_styled_diff_transcript(
        tools_frontend_slint::marks::inline_diff_transcript(DIFF_BEFORE, DIFF_AFTER).into(),
    );
    window.set_current_nav(tab.into());
    window.set_popover_open(popover);
    let weak_toggle = window.as_weak();
    window.on_toggle_theme(move || {
        let Some(window) = weak_toggle.upgrade() else {
            return;
        };
        let next = window.theme().toggled();
        window.set_theme(next);
        window.set_styled_diff(tools_frontend_slint::marks::inline_diff_styled(
            DIFF_BEFORE,
            DIFF_AFTER,
            next.palette(),
        ));
    });
    window.show()?;
    window
        .window()
        .set_size(slint::LogicalSize::new(1440.0, 900.0));

    let screenshot_err: Rc<RefCell<Option<String>>> = Rc::new(RefCell::new(None));
    if let Some(path) = screenshot {
        let weak = window.as_weak();
        let err_slot = screenshot_err.clone();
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
                let mut writer = encoder.write_header()?;
                writer.write_image_data(snapshot.as_bytes())?;
                writer.finish()?;
                Ok(())
            })();
            if let Err(error) = saved {
                *err_slot.borrow_mut() = Some(format!("could not write {path}: {error}"));
            }
            let _ = slint::quit_event_loop();
        });
    }
    window.run()?;
    if let Some(error) = screenshot_err.borrow().as_ref() {
        return Err(error.clone().into());
    }
    Ok(())
}
