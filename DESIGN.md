---
name: PvPRank Studio
description: Native desktop controls for editing a cup and comparing battle results.
colors:
  primary: "#1a1c1f"
  paper: "#ffffff"
  sidebar: "#f0f1f4"
  muted: "#606369"
  dark-ink: "#eff0f2"
  dark-canvas: "#1c1d20"
  dark-sidebar: "#121314"
  dark-muted: "#a2a5aa"
  lavender: "#b4befe"
  water: "#518fc8"
typography:
  display:
    fontFamily: "system-ui, sans-serif"
    fontSize: "24px"
    fontWeight: 600
  heading:
    fontFamily: "system-ui, sans-serif"
    fontSize: "17px"
    fontWeight: 600
  body:
    fontFamily: "system-ui, sans-serif"
    fontSize: "14px"
    fontWeight: 500
  label:
    fontFamily: "system-ui, sans-serif"
    fontSize: "12px"
    fontWeight: 500
  score:
    fontFamily: "ui-monospace, monospace"
    fontSize: "13px"
rounded:
  field: "6px"
  row: "7px"
  action: "10px"
  panel: "12px"
spacing:
  group: "8px"
  inset: "12px"
  section: "16px"
components:
  button-primary:
    backgroundColor: "{colors.primary}"
    textColor: "{colors.paper}"
    rounded: "{rounded.action}"
    height: "36px"
  search:
    backgroundColor: "{colors.paper}"
    textColor: "{colors.primary}"
    rounded: "{rounded.field}"
    height: "32px"
  type-choice:
    rounded: "{rounded.field}"
    height: "35px"
    width: "168px"
    typography: "{typography.body}"
  ranking-row:
    height: "36px"
    rounded: "{rounded.row}"
    typography: "{typography.body}"
  rule-group:
    rounded: "{rounded.panel}"
    padding: "{spacing.inset}"
---

# Design System: PvPRank Studio

<!-- impeccable:design-map -->
Read the [full design guide](.impeccable/design-full.md) for the current controls and the [version 1.0 specification](.impeccable/design-full.md#version-10-desktop-specification) for planned behavior.

## Colors

Use [Rune palette roles](crates/desktop/src/appearance.rs) for light, dark, and Catppuccin themes. Pair each [type color](crates/desktop/types.json) with its name.

The [type colors](crates/desktop/types.json) are the palette of Studio. pvprank.win and other apps have their own type palettes on purpose (owner decision of 2026-12-25). Do not make them equal.

## Typography

Use the system font for labels. Align ranks and scores to the right in a monospace font. Keep the numeric columns in place when a name wraps.

## Components

- [New format](crates/desktop/src/ui/start.rs) starts with the league. Open a saved cup directly in the [workspace](crates/desktop/src/ui/workspace.rs).
- [Rule controls](crates/desktop/src/ui/rules.rs) show type choices and form suggestions. Use the form ID to distinguish identical names.
- [Conditions](crates/desktop/src/ui/conditions.rs) and [team rules](crates/desktop/src/ui/team.rs) are sentences and counts. The JSON field stays in **Rule tools** for nested rules.
- [Matchups](crates/desktop/src/ui/matchups.rs) show each result with a shape, a number and a color.
- [Rankings](crates/desktop/src/ui/rankings.rs) keep each row selectable. **Tab** goes to the list one time. Arrow keys move in it. Preserve a pinned result when the user opens a revision.
- Use the [Rune Kit controls](crates/desktop/src/ui/mod.rs) for focus and keyboard input.
