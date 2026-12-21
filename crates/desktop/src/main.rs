#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]

#[cfg(all(target_os = "macos", not(target_arch = "aarch64")))]
compile_error!("Studio supports macOS on Apple Silicon only.");

mod appearance;
mod draft;
mod publication;
mod studio;
mod ui;
mod updates;

use rune::{App, AppSpec, ImageCache, KeyEvent, Tx, Waker, WindowOptions};
use studio::Studio;

fn setup(s: &mut Studio, waker: Waker) {
    let cache = ImageCache::new(waker);
    for (svg, width) in ui::start::icons() {
        let image = cache.load_mime(svg.clone().into_bytes(), "image/svg+xml", width, 2.0);
        s.images.insert(svg, image);
    }
}

fn poll(s: &mut Studio, _: f64, _: &mut Tx) -> bool {
    s.poll()
}

fn on_key(s: &mut Studio, ev: &KeyEvent, tx: &mut Tx) -> bool {
    s.on_key(ev, tx)
}

/// `AppSpec` wants an init function; `App::init` replaces it.
fn placeholder() -> Studio {
    unreachable!("App::init makes the state")
}

fn main() {
    #[cfg(target_os = "linux")]
    updates::remember_appimage();
    // The macOS bundle has its own icon.
    #[cfg(not(target_os = "macos"))]
    if let Err(e) = rune::set_app_icon(include_bytes!("../assets/AppIcon.png").to_vec()) {
        eprintln!("studio: icon: {e}");
    }
    let spec = AppSpec {
        min_size: Some((1080.0, 740.0)),
        setup: Some(setup),
        poll: Some(poll),
        on_key: Some(on_key),
        ..AppSpec::new("PvPRank Studio", (1360.0, 880.0), placeholder, ui::view)
    };
    let window = WindowOptions {
        resizable: true,
        min_size: Some((1080.0, 740.0)),
        ..WindowOptions::default()
    };
    // macOS: the standard Edit (undo, clipboard, select all) and Window menus beside Studio's.
    let app = App::new(spec)
        .app_id(studio::APP_ID)
        .window_options(window)
        .standard_menus();
    let handle = app.handle();
    app.init(move || Studio::new(handle)).run();
}
