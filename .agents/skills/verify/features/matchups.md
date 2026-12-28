# Compare a group and its core

A designer can read the battles between a group and its opponents, and can find what a core does not beat.

## Sub-features

- `board` checks a cell of the grid.
- `board-core` checks the open opponents of a core.
- `board-rules` checks that the advice obeys the team rules.
- `board-broken` checks a core that breaks a team rule.
- `board-rerun` checks the advice after a run that ended on another tab.
- `board-details` opens a battle from a cell.

## How to get to it (user POV)

Open a cup and wait for **Complete**. Select **Matchups**.

## Driving it with Rune

Run `pnpm test`. The replay compares the grid with `analyze --matrix`, and the open opponents with `core --top 12`.

- `board-core` must show **Best of 2** and the note that a number is not a team win rate.
- `board-rules` must offer no second Dark Pokémon with **Dark: at most 1**. `core` gives the same partners.
- `board-broken` must show **No full team can have this core. Dark: at most 1.**
- `board-rerun` must offer the partners that `core` gives for the cup with Megas.
- `board-details` must show the results at 0, 1 and 2 shields.

## Gotchas

The tab has its own shield count. It does not change **Matchup shields** in the cup rules.
The other shield counts need more battles. A count shows "…" until its battles are complete.
