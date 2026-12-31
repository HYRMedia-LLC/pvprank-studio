# Find what changes a matchup

A designer can see if other moves, other baits or another order of the charged moves change the winner of one matchup.

## Sub-features

- `alternates` checks the sentence, the baits and the movesets at 1 shield.
- `alternates-two` checks the same matchup at 2 shields.
- `alternates-moves` selects a moveset of the form.
- `alternates-theirs` selects a moveset of the opponent.
- `alternates-baits` selects other baits.
- `alternates-ways` checks the ways to play of Florges against Galarian Corsola without shields.
- `alternates-way` selects a way to play.
- `alternates-ways-shields` checks the ways to play at 1 shield in a compact window.
- `alternates-equal` checks a matchup that baits do not change.
- `alternates-many` checks a matchup with too many combinations.
- `alternates-back` returns to the ratings with Escape.

## How to get to it (user POV)

Open a cup and wait for **Complete**. Select a Pokémon, then an opponent. Select **0 shields**, **1 shield** or **2 shields**.

## Driving it with Rune

Run `pnpm test alternates`. The replay compares the selected rating with `analyze --matrix`.

- `alternates` must start with **You lose 1-1** and show **Your moves** and **Their moves**.
- `alternates-moves` must show the rating that `analyze` gives with these fixed moves. The cup must stay **Complete**.
- `alternates-ways` must start with **You lose 0-0, but you win with Moonblast first.** and show **How you play** and **How they play**.
- `alternates-way` must start with **You win 0-0**. The selected row of **Your moves** must have the rating of the way.
- `alternates-ways-shields` must show **Moonblast when the shields are gone** below **Chilling Water, then Moonblast**.
- `alternates-equal` must show **Baits do not change this result.** in place of the grid.
- `alternates-many` must tell that the moves of one side change at a time.

## Gotchas

The panel keeps the last results until the new ones are ready. A result of an older selection does not show.
A selection of other moves puts the way to play of that side back to **Simulator's choice**. A selection of baits keeps it.
A form with one charged move has no ways to play. Without shields, a way has only one move.
Return and Frustration show only in the moveset that the matchup analysis selected, because a cup cannot fix these moves.
The matchup analysis plays each pair in its own order. A battle that depends on the order can have another result.
