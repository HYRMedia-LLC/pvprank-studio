use rune::{Shadow, oklch};
use rune_kit::{CheckboxColors, Kit, PaletteSeed, SwitchLook};

use crate::studio::Appearance;

fn hex(c: &str) -> rune::Color {
    rune::color::hex(c).expect("palette color")
}

/// The Kit of `theme`. The system appearance follows the OS (or Rune's `--theme`).
pub fn kit(theme: Appearance, system_dark: bool) -> Kit {
    let mut kit = match theme {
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
    };
    legible(&mut kit);
    kit
}

fn neutral(dark: bool) -> Kit {
    let mut kit = Kit::neutral(dark);
    kit.c.text_accent = oklch(if dark { 0.79 } else { 0.45 }, 0.13, 256.0);
    if !dark {
        kit.c.border_focus = hex("#1f66cc");
    }
    kit
}

/// Gives the controls 3:1 and the small text 4.5:1 against their surfaces. The neutral tokens of
/// Rune Kit draw a white track on a white switch, and a check box border that nobody can see.
fn legible(kit: &mut Kit) {
    let edge = oklch(if kit.dark { 0.56 } else { 0.62 }, 0.01, 265.0);
    kit.c.layer_04 = edge;
    kit.c.border_weak = edge;
    kit.c.border_strong = edge;
    let ring = Shadow {
        spread: 1.0,
        color: edge,
        ..Shadow::default()
    };
    kit.elevation = kit.elevation.clone().with_input([ring]);
    // A palette theme paints each ring in its own color. The layers must keep theirs.
    kit.ring = None;
    kit.c.text_faint = kit.c.text_muted;
    kit.c.pressed = kit.c.text_base.alpha(if kit.dark { 0.1 } else { 0.08 });
    kit.metrics.switch_look = Some(SwitchLook {
        sheen: false,
        ..SwitchLook::kit(kit)
    });
    kit.metrics.checkbox = Some(CheckboxColors {
        fill: kit.c.bg_accent,
        border: kit.c.bg_accent,
        mark: kit.c.bg_base,
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use rune::Color;

    /// `top` on `surface`, as the window blends them: in sRGB.
    fn over(top: Color, surface: Color) -> Color {
        let [r, g, b, a] = top.premul_srgb(1.0);
        let under = surface.premul_srgb(1.0 - a);
        let byte = |x: f32| (x * 255.0).round() as u8;
        let [r, g, b] = [r + under[0], g + under[1], b + under[2]].map(byte);
        hex(&format!("#{r:02x}{g:02x}{b:02x}"))
    }

    fn contrast(top: Color, surface: Color) -> f32 {
        let (a, b) = (over(top, surface).luminance(), surface.luminance());
        (a.max(b) + 0.05) / (a.min(b) + 0.05)
    }

    #[test]
    fn controls_and_small_text_are_legible_in_each_theme() {
        for theme in [Appearance::Light, Appearance::Dark, Appearance::Catppuccin] {
            let kit = kit(theme, false);
            let c = &kit.c;
            let painted = kit.shadow_layers(kit.elevation.input()).next();
            let field = painted.expect("a text field has an edge").color;
            for (name, surface) in [("page", c.page), ("workspace", c.bg_base)] {
                let selected = over(c.pressed, surface);
                let switch = over(c.layer_04, surface);
                for (pair, top, under, minimum) in [
                    ("switch track, off", c.layer_04, surface, 3.0),
                    ("switch knob, off", c.knob, switch, 3.0),
                    ("switch track, on", c.bg_accent, surface, 3.0),
                    ("check box", c.border_weak, surface, 3.0),
                    ("check mark", c.bg_base, c.bg_accent, 3.0),
                    ("text field edge", field, surface, 3.0),
                    ("selected edge", c.border_strong, surface, 3.0),
                    (
                        "focus ring on a selected row",
                        c.border_focus,
                        selected,
                        3.0,
                    ),
                    ("placeholder", c.text_faint, surface, 4.5),
                    ("secondary text", c.text_muted, surface, 4.5),
                    ("rank accent", c.text_accent, surface, 4.5),
                    ("badge", c.text_accent, selected, 4.5),
                    (
                        "badge on a selected row",
                        c.text_accent,
                        over(c.pressed, selected),
                        4.5,
                    ),
                    ("text on a selected row", c.text_muted, selected, 4.5),
                    ("warning", c.warning.fg, surface, 4.5),
                    ("error", c.danger.fg, surface, 4.5),
                ] {
                    let ratio = contrast(top, under);
                    assert!(
                        ratio >= minimum,
                        "{}, {pair} on the {name}: {ratio:.2}",
                        theme.label()
                    );
                }
            }
        }
    }
}
