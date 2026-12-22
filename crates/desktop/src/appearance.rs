use rune_kit::{Kit, PaletteSeed};

use crate::studio::Appearance;

fn hex(c: &str) -> rune::Color {
    rune::color::hex(c).expect("palette color")
}

fn neutral(dark: bool) -> Kit {
    let mut kit = Kit::neutral(dark);
    if !dark {
        // The accent of the Kit has less than 3:1 contrast with a selected row.
        kit.c.border_focus = hex("#1f66cc");
    }
    kit
}

/// The Kit of `theme`. The system appearance follows the OS (or Rune's `--theme`).
pub fn kit(theme: Appearance, system_dark: bool) -> Kit {
    match theme {
        Appearance::Catppuccin => {
            let mut kit = Kit::from_palette(PaletteSeed {
                bg: hex("#1e1e2e"),
                fg: hex("#cdd6f4"),
                accent: hex("#b4befe"),
            });
            kit.c.page = hex("#191925");
            kit.c.bg_base = hex("#1e1e2e");
            kit.c.text_muted = hex("#a6adc8");
            kit.c.border_muted = hex("#323246");
            kit.c.pressed = hex("#313247");
            kit
        }
        Appearance::System => neutral(system_dark),
        Appearance::Dark => neutral(true),
        Appearance::Light => neutral(false),
    }
}
