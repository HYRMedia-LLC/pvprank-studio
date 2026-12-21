use rune_kit::{Kit, PaletteSeed};

use crate::studio::Appearance;

fn hex(c: &str) -> rune::Color {
    rune::color::hex(c).expect("palette color")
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
        Appearance::System => Kit::neutral(system_dark),
        Appearance::Dark => Kit::neutral(true),
        Appearance::Light => Kit::neutral(false),
    }
}
