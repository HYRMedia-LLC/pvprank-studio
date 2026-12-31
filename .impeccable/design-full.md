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

## Overview

**Creative North Star: "The cup workspace"**

Keep the rankings in view while the organizer checks a rule. A new cup starts with a league choice. A saved cup opens directly beside its rules.

The following sections describe the current native desktop app. The version 1.0 specification below also includes planned behavior. The public website has a separate stylesheet.

**Key Characteristics**

- One window for the cup, its rules, and its results.
- A stable position for each numeric column.
- A name or symbol for each color cue.

## Colors

Rune supplies the platform palette. System follows the operating system. Light and Dark select fixed palettes. The light and dark tokens above describe the rendered desktop colors. Use Rune roles in the app so a palette change also updates labels, borders, and inputs.

| Role | Light | Dark | Catppuccin |
| --- | --- | --- | --- |
| Workspace | paper | dark-canvas | #1e1e2e |
| Sidebar | sidebar | dark-sidebar | #191925 |
| Text and primary button fill | primary | dark-ink | #cdd6f4 |
| Secondary text | muted | dark-muted | #a6adc8 |

In Catppuccin, use lavender for the accent, #313247 for pressed rows, and #323246 for quiet borders. The native host defines the palette in `crates/desktop/src/appearance.rs`. Use the type colors in `crates/desktop/types.json` beside the type names. Water blue identifies a type. It does not indicate selection.

## Typography

Use the system font for names and instructions. Use the monospace face for scores and ranks. The token sizes describe the design panel in CSS pixels. The app uses logical points. Rune sets line height and letter spacing.

| Role | Use |
| --- | --- |
| Display | Cup name or league prompt |
| Heading | Section title, such as Balance targets |
| Body | Form name and type choice |
| Label | Type name, column heading, or status |
| Score | Right-aligned rank, wins, win rate, or rating |

## Layout

The desktop window starts at 1360 × 880 points. Check the minimum size of 1080 × 740. The sidebar and inspector start at 232 and 308 points. Give the remaining space to the results. When the results pane is narrower than 700 points, put the types below the form name in a 46-point row. Show the lists in a menu.

Center new format controls in a 520-point column. Show the 18 types in three columns. Keep the eligibility count beside **Create format**. The workspace uses a 16-point gap between sections. See `crates/desktop/src/ui/start.rs`, `crates/desktop/src/ui/workspace.rs`, and `crates/desktop/src/ui/rankings.rs`.

## Elevation & Depth

Use a flat split view. Separate the workspace and side panes with changes in tone. Give rule groups a one-point border. Use native sheets for file exchange and rule tools. Let Rune draw the sheet and control shadows.

## Shapes

Use the field radius for search and type choices. Use the row radius for cup and ranking selections. Keep type markers circular. Use the larger panel radius only around a group of related rules.

## Components

- **Primary button.** Use the submit variant for the next action. Disable **Create format** until the eligibility check returns a positive count. Disable **Run rankings** during a job. Show the failure and recovery action in the workspace.
- **Search.** Keep focus in **Find or paste Pokémon** after a selection. Review a pasted list under the field before it changes the rules. Show unclear names with their choices. Show up to five suggestions with type names. Show the ID if two names match. Arrow keys move the selection. Enter selects a form. Escape clears the query.
- **Type choice.** Show the type dot and name. Add a check mark and a pressed background when selected. An empty selection allows all types.
- **Ranking row.** Keep the whole row selectable. Open details in the inspector. Return to the rules when the user closes details. Keep the numeric columns aligned when a name wraps or truncates. Give the types their own column. **Tab** goes to the list one time. Arrow keys, **Home** and **End** move in it.
- **Quick add.** Use a check box for each group, with its count on the right. Show a mixed check box when the list has part of the group. Collapse a list of more than eight entries.
- **Condition.** Show a category, generation, stage or attack as one row with **Only** and **No**. Each cell shows the change in the forms that can enter. An active cell has a check mark and a pressed background.
- **Team rule.** Show a limit, a cost or a faction as a sentence. Open one sentence at a time to edit it. Show a problem in words next to the rule.
- **Matchup grid.** Give each result a shape: a filled triangle for a hard win or loss, an open triangle for a win or loss, an equal sign for a tie. Color is a second cue. Keep the names and the headings in view during a scroll. **Tab** goes to the grid one time. Arrow keys move in two directions.
- **Scenarios of a matchup.** Give the answer in one sentence first, then the ways to play of each side, then the baits, then the movesets of each side. Use the shapes and the colors of the matchup grid. Mark the selected ways, baits and moves. A selection stays in the panel and does not change the cup.
- **Core.** Show the open opponents below the grid. Never call a core strong and never make a score from it.
- **Rule group.** Keep the league, types, Shadow, and Mega controls together. Use a separate group for **Bans** and **Exceptions**. Give each remove button an accessible name that includes the form.

Use native hover, keyboard focus, pressed, and disabled states. A hover effect must not replace the selection indicator. See `crates/desktop/src/ui/rules.rs` and `crates/desktop/src/ui/mod.rs`.

## Do's and Don'ts

### Do

- **Do** show the previous and current values together when a rule changes.
- **Do** keep the comparison pinned when the user opens a saved revision.

### Don't

- **Don't** send an existing cup through new format setup.
- **Don't** require a list of IDs to add a ban or an exception.

# Version 1.0 desktop specification

This specification defines the version 1.0 desktop experience. The [product requirements](../PRODUCT.md) define the decisions that the organizer must be able to make.

The main task is to compare a proposed rule with the current cup. Keep the rule, the affected Pokémon, and the evidence visible together. A designer must be able to inspect a surprising result without losing the draft.

## Window and navigation

Use Rune and Rune Kit from Rust for native desktop windows. Keep the primary workflow in one window.

| Area | Content and behavior |
| --- | --- |
| Sidebar | Show local projects, community formats, and saved revisions. Allow search, collapse, and resize. A copy of a community format opens as a local project. |
| Tab strip | Give each named experiment its own tab. Keep the selected revision, filters, scroll position, and pinned Pokémon in each tab. |
| Toolbar | Show the project, revision, league, and snapshot. Keep the analysis mode and **Run** action near the results. |
| Workspace | Give the current table, editor, or chart the most space. Support resizable panes and a full-width view. |
| Inspector | Show the current selection. Keep pinned comparisons visible when the selection changes. |
| Activity area | Show pending jobs, progress, save status, and connection state. Open the queue without leaving the workspace. |

At narrow widths, collapse the sidebar first. Move the inspector into a panel that the user can reopen. Keep the selected row visible. Allow horizontal scroll in wide matrices. Keep row and column labels visible during scroll.

Start on **Choose a league**. For a new format, ask for a league first. Then show the name, types, Shadow and Mega settings, and the eligible form count. **Create format** opens the workspace and runs the rankings.

Open saved revisions, example cups, community cups, imports, and duplicates directly in the workspace. Use the sidebar to find a cup. Show **Cup rules** beside the rankings. Let the user search for a form to add a ban or an exception. Selecting a ranking opens the Pokémon details in the same pane. Closing the details restores the rules. The sign-in prompt belongs to an action that needs an account.

## Workspaces

| Workspace | Primary view | Action |
| --- | --- | --- |
| Overview | Health, coverage, highest-impact warnings, and changes since the baseline | Open the evidence for a warning. |
| Rules | Rule editor beside the eligible roster and the change in form count | Inspect an exclusion or preview a change. |
| Rankings | Overall and scenario ranks, scores, movesets, and rank changes | Pin a Pokémon or inspect a matchup. |
| Matchups | Battle rating matrix with shield, energy, and moveset controls | Compare scenarios or open the battle timeline. |
| Meta | Predicted, curated, or observed field, type distribution, and adaptation rounds | Change opponent weights or inspect a core. |
| Balance | Dominance, counter cycles, diversity, and recovery after a lost lead | Trace a warning to opponents, lineups, and runs. |
| Optimize | Objectives, locked rules, candidate changes, and tradeoffs | Test a candidate or create a revision. |
| Compare | Two revisions with rules, rank changes, and gains and losses in viability | Set a baseline or restore a revision as a draft. |
| Publish | Compatibility check, private preview, ranking differences, and public fields | Confirm publication or manage a linked format. |

## Rule editing

The editor separates **Eligible Pokémon** from **Roster rules**. A rule names its scope. For example, a limit of one Mega can apply to the six registered Pokémon or the three selected Pokémon.

The basic editor shows type selectors and exceptions. The advanced editor shows nested groups and their operators. If the basic editor cannot represent a group, retain the group and link to the advanced editor.

When a user changes a rule, update eligibility, type counts, and conflicts immediately. Show each affected form under **Added** or **Removed**. Keep a conflicting edit in the draft. Identify the rule and offer a correction before a run.

Offer **Undo** and **Redo** for draft edits. **Save revision** preserves the rules and records the parent revision. **Try change** opens a separate experiment. A locked rule shows its scope and the reason for the lock.

## Selection and evidence

Selecting a Pokémon in any workspace opens the same inspector. Show the exact form, types, eligibility reason, scenario ranks, movesets, counters, and changes across revisions. Show its contribution to a warning and the assumptions behind that result.

**Pin** keeps an entry for side-by-side comparison. **Open matchup** retains the selected forms, moves, shields, and starting energy. A return action restores focus to the original cell or row.

### Example decision

Copy Willpower Cup at 1,500 CP. Remove the Gardevoir ban. The preview admits Gardevoir and Shadow Gardevoir. Mega Gardevoir remains excluded by the Mega rule.

Compare Confusion with Charm. Keep Synchronoise and Triple Axel fixed. Use one shield each and zero starting energy. The comparison shows the rank for each fast move and which matchups change winners. Mark the fast move as a simulation assumption. The published eligibility rules stay the same.

## Charts and tables

| View | How to read it |
| --- | --- |
| Matchup heatmap | Rows identify the subject. Columns identify the opponent. Each cell gives the subject's raw battle rating and outcome. Mark missing battles separately from ties. |
| Counter network | Arrows point from the winner to the loser. Select an edge to inspect the battle. Change shields to test whether a cycle persists. |
| Type distribution | Show counts and the denominator. A dual-type form can contribute to two type counts. |
| Meta evolution | Label each round and its source. Keep predicted shares separate from tournament observations. |
| Rank movement | Keep the baseline on the left. Label entries that joined or left the field. Show a change in rank only for entries in both runs. |
| Recovery | Show the lineup, lost-lead condition, strategy, sample size, and uncertainty. Identify the game or series under test. |

Every chart has an equivalent table. Preserve selection when switching views. Show the scenario, active filters, and subset size. A filtered display must not silently change the population for a score.

## Jobs and revisions

Show immediate rule checks while background work prepares preliminary results. Label the last complete run with its revision and time. A change to any run input marks those results **Out of date**.

| State | What the user sees |
| --- | --- |
| No results | Explain which inputs are missing. Otherwise offer **Run**. |
| Queued or running | Show the stage and completed work where known. Keep the draft editable. Offer **Pause** and **Cancel** where available. |
| Paused | Show the saved progress and **Resume**. |
| Canceled | Keep the input settings and previous complete run. Offer a new run. |
| Failed | Identify the failed step. Offer **Retry** and a way to inspect the cause. |
| Complete | Identify the input revision. Show **Compare** if the draft has changed. |

A result belongs to the experiment that requested it. A late result cannot replace a newer run. If an edit affects only the draft, keep the completed run available for comparison.

## Sharing and privacy

Separate **Save locally**, **Export**, and **Publish to PvPRank**. Before an export, identify unsupported rules and private fields in the selected file. Before publication, show the target account, public URL, proposed rules, and selected report sections.

If the remote revision changed, offer a comparison before any update. If the service rejects a rule, focus that rule in the editor. A failed publication preserves the local draft and the previous public version.

Keep AI and diagnostics off by default. Show which content will leave the device before a user sends it to an external provider. Explain which actions require a network connection when the app is offline.

## Appearance and accessibility

Use a Studio identity within the PvPRank product family. Follow the system light or dark theme by default. Offer System, Light, Dark, and Catppuccin at the bottom of the sidebar. Keep the choice on the device. Use the system font, tabular digits, and right-aligned numeric columns. Reserve the accent color for selection and the primary action.

Use text and symbols as well as color for outcomes and warnings. Show focus in both themes. Respect system text scaling and reduced motion. A screen reader must announce form names, matrix coordinates, outcomes, and changes in job status.

Use native menu shortcuts for opening, saving, searching, and undoing edits. **Tab** moves between controls. Arrow keys move within a table, matrix, or group. **Enter** opens the selected item. **Escape** closes the current panel and restores focus. A menu action must be available for each drag or pointer-only gesture.
