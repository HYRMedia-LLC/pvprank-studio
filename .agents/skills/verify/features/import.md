# Import Nightfall Cup

An organizer can preview a rules file and rank a local copy.

## Sub-features

- `sample` checks the downloadable JSON file.
- `import` checks the rule preview and ranking count.

## How to get to it (user POV)

Open **Import Nightfall Cup** on the home page or in **Tutorials**. Select **Nightfall Cup JSON file**. In Studio, open **Formats & history**, then **PvPRank**.

## Driving it with Playwright and Rune

Preconditions: Use the bundled sample. Do not contact PvPRank.

- Run `node site/check.mjs`. The download must match `examples/pvprank.json`.
- Run `npm test`. Choose **Import PvPRank JSON**. Check the eight-point budget in `format-preview.png`.
- From **Import rules**, select **Import PvPRank format** and open the same file. Select **Open local copy**. Wait for **Complete**. Check `local-copy.json` for 160 forms and 12,720 matchups.
- Check `scores.png`. A file with only rankings must not offer **Open local copy**.

## Gotchas

A public ranking file lacks the rules. Do not replace the sample with a live format.
