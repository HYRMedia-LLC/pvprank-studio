# Import Nightfall Cup

An organizer can preview a rules file and rank a local copy.

## Sub-features

- `sample` checks the downloadable JSON file.
- `import` checks the rule preview and ranking count.
- `import-kept-name` checks a file with a limit name that PvPRank keeps for its own rules.

## How to get to it (user POV)

Open **Import Nightfall Cup** on the home page or in **Tutorials**. Select **Nightfall Cup JSON file**. In Studio, open **Formats & history**, then **PvPRank**. In a terminal, run `pvprank-studio import-pvprank examples/pvprank.json`.

## Driving it with Playwright, Rune and the CLI

Preconditions: Use the bundled sample. Do not contact PvPRank.

- Run `node site/check.mjs`. The download must match `examples/pvprank.json`.
- Run `npm test`. Choose **Import PvPRank JSON**. Check the eight-point budget in `format-preview.png`.
- From **Import rules**, select **Choose a file…** and open the same file. Select **Open local copy**. Wait for **Complete**. Check `local-copy.json` for 160 forms and 12,720 matchups.
- Check `scores.png`. A file with only rankings must not offer **Open local copy**.
- Check `import-kept-name.png`. The replay changes the name of the limit to `mega`. Studio must show `Import failed. PvPRank keeps the limit name "mega" for its own rules. Give the limit another name.` and must not offer **Open local copy**.
- Run `.agents/skills/verify/scripts/cli-proof.mjs`. `import-mega` and `import-restricted` must have exit code 1, the same message, and an empty output. `import-valid` and `import-similar` must have exit code 0.

## Gotchas

A public ranking file lacks the rules. Do not replace the sample with a live format.
To run only the desktop part, use `npm test -- imports`.
