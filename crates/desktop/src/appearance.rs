use effect_rune::{EffectView, Registry};
use effect_rune_runner::{RunnerState, Theme};
use rune_kit::{Kit, PaletteSeed};
use std::sync::atomic::{AtomicU8, Ordering};

#[derive(serde::Deserialize, Clone, Copy)]
pub enum Appearance {
    System,
    Light,
    Dark,
    Catppuccin,
}

// The runner hosts one window. Its Kit factory receives only the OS appearance.
static CHOICE: AtomicU8 = AtomicU8::new(Appearance::System as u8);

pub fn select(choice: Appearance) -> Result<(), String> {
    CHOICE.store(choice as u8, Ordering::Relaxed);
    Ok(())
}

fn palette(system_dark: bool) -> Kit {
    let choice = CHOICE.load(Ordering::Relaxed);
    if choice == Appearance::Catppuccin as u8 {
        let mut kit = Kit::from_palette(PaletteSeed {
            bg: rune::color::hex("#1e1e2e").unwrap(),
            fg: rune::color::hex("#cdd6f4").unwrap(),
            accent: rune::color::hex("#b4befe").unwrap(),
        });
        kit.c.page = rune::color::hex("#191925").unwrap();
        kit.c.bg_base = rune::color::hex("#1e1e2e").unwrap();
        kit.c.text_muted = rune::color::hex("#a6adc8").unwrap();
        kit.c.border_muted = rune::color::hex("#323246").unwrap();
        kit.c.pressed = rune::color::hex("#313247").unwrap();
        kit
    } else {
        Kit::neutral(if choice == Appearance::System as u8 {
            system_dark
        } else {
            choice == Appearance::Dark as u8
        })
    }
}

pub fn install(state: &mut RunnerState, theme: Theme) {
    // with_theme consumes the view. Preserve the runner's reader, commands and menus.
    let empty = EffectView::new(Registry::new(), |s: &mut RunnerState| &mut s.fx);
    let view = std::mem::replace(&mut state.fx, empty);
    state.fx = view.with_theme(match theme {
        Theme::Light => |_| palette(false),
        Theme::Dark => |_| palette(true),
        Theme::System => palette,
    });
}
