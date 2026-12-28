# Add many bans at once

An organizer can ban a pasted list, a group of forms, or the top of an official league list.

## Sub-features

- `paste-list` and `paste-added` check a list with clear, unclear and unknown names.
- `word-order` and `all-forms` check the search for one species.
- `quick-add`, `quick-undo` and `quick-remove` check the groups.
- `quick-top` checks the official Great League list against the CLI.

## How to get to it (user POV)

Open a cup. In **Cup rules**, use **Find or paste Pokémon** or **Quick add** under **Bans** or **Exceptions**.

## Driving it with Rune

Run `pnpm test`. The replay opens Willpower Cup, which starts with three bans.

- `paste-added` must show seven bans. Wargreymon has no match and must stay in the field.
- `quick-remove` must keep the Gardevoir ban after **Gen 3** goes.
- `quick-add` must show 109 bans, a check for **Legendaries**, and a mixed check for **Gen 1**.
- `quick-top` must show the field that `quick-add --top 25` and `analyze` give in the CLI: 331 forms. A second `--top 25` must change nothing.

## Gotchas

A field with one line removes line breaks from pasted text. Studio changes them to commas first.
A ban on a regular form covers its Shadow form, so a Top 50 ban can add fewer than 50 entries.
The first ten Great League forms are not eligible in Willpower Cup, so **Top 10** does not change its field.
