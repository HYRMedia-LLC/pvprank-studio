# Set conditions and team rules

An organizer can permit or exclude groups of forms, and can limit the combination of a team.

## Sub-features

- `conditions`, `conditions-run` and `conditions-removed` check one condition and its count.
- `conditions-again` checks that the count changes when another rule changes while **Conditions** is open.
- `small-cup` checks a cup with too few strong forms for an Overall score.
- `no-team` checks that **Balance** warns about a cup that cannot make a team.
- `board-small` checks the same warning in **Matchups** and **Cup rules** for a cup without team rules.
- `no-separate-types` checks the message for a cup in which **No shared types** permits no team.
- `team-limit` checks a limit as a sentence and its number of forms.
- `team-shadow` checks that the search finds the Shadow group.
- `publish-team` checks the team rules that **Publish** offers for PvPRank.
- `level-cap` checks the level select.

## How to get to it (user POV)

Open a cup. In **Cup rules**, select **Conditions**, **Team rules** or **Level cap**.

## Driving it with Rune

Run `pnpm test`. The replay opens Willpower Cup with 334 eligible forms.

- `conditions` must show the number of forms that the CLI command `analyze` gives for the same draft.
- `conditions-run` must show the same number after a ranking run.
- `conditions-again` must show a number and no `…` after a click on **Shadows**.
- `small-cup` must show no ranks. It must name the lists that have scores.
- `no-team` must show **This cup has no legal team** and its reason above the measures of three Paldean forms.
- `board-small` must show **The team needs 6 Pokémon, but the cup has 3.** in both places, and no pairs. The CLI commands `core` and `optimize` give the same reason.
- `no-separate-types` must show **The cup does not have 6 Pokémon without a shared type.**
- `team-limit` must show **Steel: at most 1** and the number of Steel forms.
- `team-shadow` must show **Shadow: at most 1** and the number of Shadow forms.
- `publish-team` must show the limit, **Mega or Primal: at most 1**, and **Apply team rules**.

## Gotchas

The counts come from a worker thread. The replay waits for the row of the new condition before it reads the count.
A team rule does not change a rank, so the results stay current.
