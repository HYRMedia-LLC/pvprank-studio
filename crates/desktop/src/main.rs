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

/// The default and smallest window sizes. The site's screenshots use the same file.
#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
struct WindowSize {
    size: (f32, f32),
    min_size: (f32, f32),
}

fn window_size() -> WindowSize {
    serde_json::from_str(include_str!("../window.json")).expect("window.json")
}

/// Gives the process the AppUserModelID of the Start menu shortcut, so that Windows groups
/// the window with the shortcut on the taskbar. Rune does not set it on Windows.
#[cfg(target_os = "windows")]
fn set_app_user_model_id() {
    use windows_sys::Win32::UI::Shell::SetCurrentProcessExplicitAppUserModelID;
    // Windows takes a NUL-terminated UTF-16 string.
    let id: Vec<u16> = studio::APP_ID.encode_utf16().chain([0]).collect();
    // SAFETY: `id` is a NUL-terminated wide string that lives until the call returns.
    let result = unsafe { SetCurrentProcessExplicitAppUserModelID(id.as_ptr()) };
    if result < 0 {
        eprintln!("studio: app id: HRESULT {result:#010x}");
    }
}

fn main() {
    #[cfg(target_os = "windows")]
    set_app_user_model_id();
    #[cfg(target_os = "linux")]
    updates::remember_appimage();
    // The macOS bundle has its own icon.
    #[cfg(not(target_os = "macos"))]
    if let Err(e) = rune::set_app_icon(include_bytes!("../assets/AppIcon.png").to_vec()) {
        eprintln!("studio: icon: {e}");
    }
    // Before the first use of the game data. The built-in copy serves when this fails.
    if let Err(e) = studio_library::use_kept_data() {
        eprintln!("studio: game data: {e}");
    }
    let size = window_size();
    let spec = AppSpec {
        min_size: Some(size.min_size),
        setup: Some(setup),
        poll: Some(poll),
        on_key: Some(on_key),
        ..AppSpec::new("PvPRank Studio", size.size, placeholder, ui::view)
    };
    let window = WindowOptions {
        resizable: true,
        min_size: Some(size.min_size),
        ..WindowOptions::default()
    };
    // macOS: the standard Edit (undo, clipboard, select all) and Window menus beside Studio's.
    let app = App::new(spec)
        .app_id(studio::APP_ID)
        .window_options(window)
        .standard_menus()
        .on_quit(|s, _| s.quit());
    let handle = app.handle();
    app.init(move || Studio::new(handle)).run();
}
