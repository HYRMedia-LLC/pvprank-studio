# Studio verification map

Use the [launch and doctor checks](../SKILL.md) first. Keep the same `STUDIO_PROOF` directory for one run.
Use `node site/check.mjs --release` once for the browser paths. Use `pnpm test` once for the desktop paths,
and `.agents/skills/verify/scripts/cli-proof.mjs` once for the CLI paths. Then run `node site/fixtures.mjs` to compare the guides and example with the replay.

- [Install and navigate](install.md) covers the release links, mobile menu, guide lists, and deep links.
- [Change the Willpower rules](willpower.md) covers the web example, a saved revision, and a matchup reversal.
- [Import Nightfall Cup](import.md) covers the sample file, local copy, and invalid input.
- [Check a roster](roster.md) covers the registered six and selected three.
- [Add many bans at once](quick-add.md) covers a pasted list, the groups, and the top of an official league list.
- [Set conditions and team rules](rules.md) covers the counts, the sentences, and the level cap.
- [Find what changes a matchup](alternates.md) covers other moves, other baits, other ways to play, and the way back.
- [Compare a group and its core](matchups.md) covers the grid, the details, and the open opponents.
- [Review a rule change](optimize.md) covers search, balance, and local preparation for publication.
- [Rank a league](leagues.md) covers the lists of the seven leagues.
- [Read the balance of an official cup](analyze.md) covers the win counts, the raw matrix, and the shield counts.
- [Explain why a form cannot enter](explain.md) covers a ban, a type, the CP limit, and a permitted form.
- [Prepare a publication](publish.md) covers the local checks and the names that PvPRank keeps.
- [Update the built-in game data](data-update.md) covers the data script and the download.

Most names under **Sub-features** are the names of scenes in `STUDIO_PROOF`, or of CLI cases in `cli/summary.json`.
To run some scenes alone, name their groups, for example `pnpm test publish tools`. `pnpm test --list` shows the groups.

Use all entry points for a changed feature. Check visible results and saved state. Report each missing precondition or failed step. Keep the expected result until you can explain a change with a fixture.
