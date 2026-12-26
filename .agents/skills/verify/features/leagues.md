# Rank a league

A designer can open each league and read the rankings that PvPRank publishes for it.

## Sub-features

- `launch` checks the names of the leagues in the list, with **Little Cup** for 500 CP.
- `open` checks Great League with 1,510 forms.
- `league-500`, `league-2500` and `league-10000` check the other leagues.
- `league-mega-1500`, `league-mega-2500` and `league-mega-10000` check the leagues with Mega forms.
- `league-ban` checks the changes of rank after one ban.

## How to get to it (user POV)

Select **New format**, a league, and **Create format**. For a Mega league, turn on **Mega** and select **Run rankings**. In a terminal, run `pvprank-studio analyze <draft>`.

## Driving it with Rune and the CLI

Preconditions: The doctor check passes. The replay uses the built-in game data.

- Run `npm test -- creation leagues mega-leagues open-cup league-ban`. Each league scene must show the ranks and the scores of the CLI. The first 100 forms of each league, except 500 CP, must have the order in `data/official/leagues.json`.
- Check the list under **Choose a league** in `launch.png`. Its first league must be **Little Cup**, 500 CP. `launch` is a scene of the group `creation`.
- Check the line above the search in `league-mega-10000.png`. It must show **Official Mega Master League ranking**.
- Run `.agents/skills/verify/scripts/cli-proof.mjs`. It checks that each league has all seven lists, and that `quick-add --top 3` bans the first three forms of the published list.

## Gotchas

The 500 CP list of PvPRank is Little Cup, which has rules of its own. An open cup at 500 CP has a custom ranking, so its order is different from that list.
The **Change** column compares with the run before it. After you turn on **Mega**, each Mega form shows **New**.
