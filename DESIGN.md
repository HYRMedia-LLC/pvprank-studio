# PvPRank Studio desktop design

This specification defines the version 1.0 desktop experience. The [product requirements](PRODUCT.md) define the decisions that the organizer must be able to make.

The main task is to compare a proposed rule with the current cup. Keep the rule, the affected Pokémon, and the evidence visible together. A designer must be able to inspect a surprising result without losing the draft.

## Window and navigation

Use Effect UI with Rune for native desktop windows. Keep the primary workflow in one window.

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
