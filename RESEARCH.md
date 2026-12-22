# What format designers want from PvPoke

Date of research: 2026-12-22. PvPoke source read at commit `175bbf4`. Studio source read at version 0.3.12.

## Question and method

**Question.** What do designers and players of custom formats ask PvPoke to add or fix, and which of these wishes does Studio not satisfy?

- I got all 411 issues and pull requests in `pvpoke/pvpoke`, open and closed, and their 505 comments. I read all titles. I then read about 70 items on formats, with their comments. Some long texts were cut. The repository has no Discussions.
- I read the PvPoke Custom Rankings source, its commit history and its wiki. I also read the filters of the 150 cup files in the repository.
- I read six design notes by the Silph Arena meta team. They show the work of format designers. They are not requests to PvPoke.
- I checked each Studio status in the source code. For four items I also ran the existing 0.3.12 CLI build.
- **Evidence strength.** *Strong*: three or more independent sources, or designers and users agree. *Medium*: two sources, or one source and proof in the code. *Weak*: one source. The word **Inference** marks my conclusions.

## Ranked needs

| # | Need | Evidence | Studio status | Best sources |
| --- | --- | --- | --- | --- |
| 1 | Filters that express any cup rule, and settings that import without loss | Strong: 5 requests or bugs, filter commits from 2019 to 2026, 150 cup files | **Part.** The engine has the filters. The desktop needs JSON for most of them. The PvPoke import refuses many | [#25], [#263], [#136], [#28] |
| 2 | My own meta: an editable group of opponents with weights | Strong: 4 items and the PvPoke wiki | **No.** Fields are equal weights or a simulation | [#54], [#276], [#224], [wiki] |
| 3 | Rankings without Elite or Legacy moves, and more than one moveset per form | Strong: 7 items, 2019 to 2026 | **Part.** Manual moves for one form at a time. No regular-moves mode and no second moveset | [#39], [#402], [#369], [#116] |
| 4 | Team cores and core breakers | Medium: 3 notes from one team. No PvPoke request | **No.** Studio measures single forms | [Commander], [Obsidian], [Factions] |
| 5 | Slot and point formats: make, check and show | Strong: 3 items and 2 designer notes | **Part.** Rules and a roster check exist. You must write JSON. Point costs are not in the rankings or the CSV | [#240], [#279], [#171], [Nemesis] |
| 6 | Few hard counters, few RPS triangles, more diversity | Medium: 4 notes from one team. No PvPoke request | **Has** RPS, hard pairs and pressure (experimental). **No** diversity measure | [Lunar], [Obsidian] |
| 7 | Save and share a format or matrix by link | Medium: 2 independent items and the owner. [#370] is from this project's own team | **Part.** Files, revisions and publication. No link for a draft or a matrix | [#370], [#264], [#18] |
| 8 | A matrix that you can read, sort and total | Medium: 3 items | **Part.** Matrix is a CSV export only. The screen shows one form at a time | [#176], [#349], [#342] |
| 9 | Useful columns in the exported rankings | Medium: 5 items | **Part.** Roles, moves and dex number. No points, Elite mark, IVs, level or CP | [#279], [#278], [#288], [#161] |
| 10 | Search with "not", "and", "or" (draft leagues) | Medium: 3 items | **Part.** One plain text search. No operators, so you cannot exclude Shadow forms | [#401], [#27], [#99] |
| 11 | Full rankings for any cup, not a short version | Strong: 4 items | **Has** all roles for a custom cup | [#78], [#276], [#137] |
| 12 | Build cost and access to the Pokémon | Medium: 1 request and 4 designer notes | **Part.** Filters for XL, cost and buddy distance, in JSON only. No cost measure | [#257], [Lunar] |
| 13 | Speed and large fields | Medium: 2 items and the wiki | **Has** | [#95], [#39], [wiki] |
| 14 | Usage and win data after an event | Weak: 1 designer note, 1 pull request | **No.** Planned for 1.0 | [Factions], [#224] |
| 15 | 500 CP support | Medium: 3 items | **Part.** Has the league and rankings. Has the same level error as PvPoke | [#351], [#178], [#400] |
| 16 | Use on a phone | Weak: 2 bug reports, no request about formats | **No.** Desktop and CLI only | [#285], [#389] |

## Details per need

### 1. Filters and import

- A user asked for "All but Legendary and Mythical" for community tournaments: "Lots of communities prohibits Legendaries and Mythicals to make the tournaments more accessible to everyone." ([#25], 2019-05-06, closed). PvPoke then made Custom Rankings.
- An include filter by Pokédex number "never finishes generating." ([#263], 2024-01-28, open). PvPoke added more than one number range on [2026-05-12](https://github.com/pvpoke/pvpoke/commit/19ac9c43).
- "Cannot include just a Shadow or XL Pokemon anymore." ([#136], 2021-02-25, closed and fixed).
- **Studio code.** `crates/formats/src/eligibility.rs` has nested filters for tag, move, move type, dex, generation, stage, XL, cost and distance. The rules pane shows league, types, Shadow, Mega, bans, exceptions and Quick add. All other filters need JSON in **Rule tools** (`ui/tools.rs`).
- **Studio import, tested.** An exclusion of Legendary and Mythical gives `Unsupported exclusion tag 'legendary'.` A dex filter gives `Invalid PvPoke settings. unknown variant dex`. The parser (`crates/formats/src/pvpoke.rs`) knows only type, ID and tag filters.
- **Measured.** 57 of the 150 cup files in PvPoke use a filter shape that this parser refuses. The main causes are an ID-only list of allowed forms (25), a tag other than Shadow or Mega (21) and a move filter (10). This is a static comparison of filters. These files are not Custom Rankings exports.
- **Inference.** The advanced filters can already express most of these rules. The gap is the import and the screen, not the engine.

### 2. My own meta

- "What about allowing us to actually customize the pokemon we want to rank our team against?" ([#54], 2020-02-20, open). The owner said that custom groups in the team builder are "definitely high on the list of things I'd like to do."
- "I'd like avoid handpicking the 30-40 pokemon for the meta and would just want it automatically generated based on the cup's pokemon." ([comment on #276](https://github.com/pvpoke/pvpoke/issues/276#issuecomment-2231552134), 2024-07-16).
- A contributor to the Factions rankings wrote "I updated weights based on point values and" cycle usage data ([#224], 2023-03-04, open).
- PvPoke needs "a group of 30-40 handpicked Pokemon" for each cup. Weights are "`0` to `10`" ([wiki]).
- A request for a larger group than 100 was declined for the main site ([#173], 2021-11-09, open).
- **Studio code.** `crates/analysis/src/forecast.rs` starts from equal weights. The balance uses the strongest 200 forms. There is no input for a group or for weights. `PRODUCT.md` plans it.

### 3. Moves

- "It would be an amazing feature to be able to click a checkbox to display also Pokemon without legacy moves." ([#39], 2019-11-18, open).
- "it would be nice to know what moves to use while we wait to get an etm." ([#369], 2026-04-15, open).
- An open pull request "Adds a **Regular moves only** checkbox to Custom Rankings" ([#402], 2026-10-15).
- "There are some top meta Pokemon which have multiple viable movesets and potentially different matchups" ([#116], 2020-10-01, open). [#363] (2026-03-14) asks for a second Forretress. [#17] (2019) and [#72] (2020) also question the one selected moveset.
- The owner explained the limit: "the number sims you have to run explodes if you do multiple movesets." ([comment on #39](https://github.com/pvpoke/pvpoke/issues/39#issuecomment-556045643), 2019-11-20).
- **Studio code.** **Choose moves** sets one moveset for one form. The game data has `eliteMoves`, but no Studio crate reads it. Therefore Studio does not mark an Elite move.

### 4. Cores and core breakers

- The Silph designers tested by "analyzing potential team cores for each Commander, the strength of those team cores, and their corresponding core breakers." ([Commander], 2021-04-24).
- They named "the threat of the Lickitung-Deoxys core" as a reason for a restriction ([Obsidian], 2022-03-01).
- They kept Umbreon restricted because of its bulk "alongside how well it forms a core with the now unrestricted Nidoqueen" ([Factions]).
- **Studio code.** `crates/analysis/src/metrics.rs` measures hard pairs, pressure and cycles of single forms. Nothing measures two or three Pokémon together. `ANALYSIS.md` describes pair checks as 1.0 work.
- **Limit.** No PvPoke issue that I read asks for a core tool. This need comes from designers only.

### 5. Slots and points

- A user reported wrong tiers: two Pokémon "are supposed to be 1 point tier but are currently assigned 0 points." ([#240], 2023-04-22, closed and fixed). A person typed these tiers by hand (**inference**).
- "can you include functionality to output one column which mentions points too?" ([#279], 2024-08-14, open).
- The owner delayed Brawler Cup training "due to the team building requirements." ([comment on #171](https://github.com/pvpoke/pvpoke/issues/171#issuecomment-962650306), 2021-11-07).
- Designers hoped that "a double-restricted slot ruleset hugely increases the diversity we see" ([Nemesis], 2022-03-29).
- PvPoke reads `tierRules` and `slots` from cup files. Its Custom Rankings page has no control for them.
- **Studio code.** `crates/formats/src/roster.rs` has budget, points, limits, factions and no shared types, with clear violations. The desktop shows these rules in words only in the PvPRank import preview (`ui/pvprank.rs`). To edit them you must write JSON. The roster check needs typed form IDs. The rankings do not show the cost or the slot of a form.

### 6. Balance and diversity

- "In the past we've seen Dark, Fighting, Psychic hard-counter triangles pop up and that's something we're specifically trying to avoid here." ([Lunar], 2021-09-26).
- "this cup has been designed to minimise hard counters where possible" ([Lunar]).
- Designers wanted "a meta where most of the strongest Pokémon available have open matchups with one another." ([Obsidian], 2022-03-01).
- **Studio.** Hard pairs, peak pressure and cycle exposure answer these three goals directly. **Test changes** searches for bans that improve them. This is the largest advantage over PvPoke.
- **Gaps.** No crate calculates effective species or another diversity value. The measures use one shield setting per run, with equal shields and no energy lead.

### 7 and 8. Sharing and the matrix

- This project's own team proposed "matrix session persistence, shareable links" ([#370], 2026-04-28, closed). The owner answered: "I'm actually working on allowing Matrix Battle links right now". The PvPoke page now says that links work "for up to 16 custom Pokemon (8v8)."
- "In the event that invalid JSON is provided, an error message should be provided instead of hanging the browser tab." ([#264], 2024-01-28, open). Studio gives an error message.
- "it would be really nice if off to the side there was a total of how many white vs purple stars each pokemon gets" ([#176], 2021-12-18, open). [#349] (2025-11-28) added a sort by column.
- "clumsy ux annoying especially when simulating in matrix using long meta lists" ([#342], 2025-10-15, open), about the removal alert.
- **Studio code.** The desktop reads the matrix only for the selected form (`ui/inspector.rs`). The rankings CSV has wins, hard wins and hard losses.

### 9 and 10. Export and search

- "It would be quite useful if the legacy status of moves was somehow included in the CSVs." ([#278], 2024-08-05, open). "Please add Rank 1 IV when exporting to CSV." ([#288], 2024-11-08, open). PvPoke added Elite marks on 2026-02-02 ([#338]).
- "For our draft league using custom rankings, there's an issue of not being able to see a shadow version of a mon if the non shadow has been chosen already." ([#401], 2026-10-11, open).
- Search by move is "quite useful for custom draft leagues where you want to find, for example, the best razor leafer left in the draft." ([#27], 2019-07-09, closed, released).
- **Studio code.** The search is one substring over name, ID, types and moves (`ui/mod.rs`). A ban on the regular form also bans the Shadow form. I tested `{"not":{"form":"drifblim"}}`: it excludes only the regular form. A designer must know this JSON.

### 11 to 16. Other needs

- **Full rankings.** The owner said that Custom Rankings "is a more streamlined version of the full rankings" ([comment on #78](https://github.com/pvpoke/pvpoke/issues/78#issuecomment-636473853), 2020-05-31). The owner does not support each format: "it's unfortunately not a feasible or basic feature." ([comment on #137](https://github.com/pvpoke/pvpoke/issues/137#issuecomment-786162389), 2021-02-25). Studio gives Overall, five roles and Consistency.
- **Cost.** "It would be really nice if there was a way to see at a glance in the ranking list which pokemon will cost a lot to build" ([#257], 2023-09-07, open). Designers banned Pokémon for "accessibility issues" ([Lunar], [Obsidian]) and changed a Commander because "we didn't want to require an Elite TM" ([Commander]).
- **Speed.** The full PvPoke process "may take 2-5 minutes" for one step ([wiki]). One user ran out of memory ([#95], 2020-07-27, open). On this Mac, with a build in progress, the Studio CLI analyzed Willpower Cup (334 forms) in 0.13 s and an open 1,500 CP field (1,510 forms) in 1.7 s. This is one run each, not a benchmark.
- **500 CP.** PvPoke ranks two species that "can't reach 500 CP or less at their floor", Larvesta and Kubfu ([#400], 2026-10-09, open). I tested Studio: `explain` also permits both forms at 500 CP. The game data has their level floors (20 and 15).
- **Usage data.** "We analyzed usage and win rate data to help us decide on our restricted list" ([Factions], no date on the page).

## What Studio should do next

The order is designer value divided by work. The work sizes are my estimates from the source code.

1. **Import all PvPoke filters (small).** Map tag, dex, move, move type, cost, distance and evolution to the advanced filters that exist. Accept an ID-only list. This removes the main causes of refusal in need 1.
2. **Regular moves only (small to medium).** Read `eliteMoves`. Add one switch, a mark on each Elite move and a CSV mark. First decide how to label the result: rankings must equal PvPRank, and this mode changes them.
3. **Visual editor for filters, slots and points (medium).** Replace JSON for the common cases. Let the designer select forms for a point tier or a slot. Show the cost and slot in the rankings and the CSV. Add "this form only" to a ban.
4. **Your own meta (medium).** Start from the top 30 to 40 forms. Let the designer add, remove, weight and paste forms. Use this field in Balance and Meta. Keep the official rankings unchanged.
5. **Matrix view (medium).** Show the group from item 4 in a grid with totals and a sort. It is easier to read than the full field.
6. **Core report (medium to large).** For each legal pair, show the part of the field that neither member beats, and the forms that beat both. Label it as one-on-one evidence, not a team win rate.
7. **Diversity value (small, but less evidence for a number).** Show effective species for the selected field.
8. **Search operators (small).** Support `!`, `&`, `,` and `@move`, as in PvPoke.
9. **Level floor at 500 CP (small).** Explain or exclude forms that cannot be legal. First compare with PvPRank, because the rankings must stay equal.

I do not recommend a phone app, a usage-data import or an API now. The evidence for formats is weak, or the data is not available.

## Limits of this research

- **Reddit is not covered.** It refused one request, and the search tool cannot open it. The opinions of r/TheSilphArena and r/TheSilphRoad are missing.
- **Discord, X, YouTube and Patreon are not covered.** I found no design notes from Devon Corp, GO Battle League, draft leagues or streamers. Only [#401] and [#27] speak for draft leagues.
- `silph.gg` did not answer. I read Internet Archive copies from 2023. Two pages (Sorcerous and Marsh) did not load. The notes cover 2021 and 2022, so they can be out of date.
- GitHub users know how to write code more often than other players. This source gives too much weight to data, export and filter needs (**inference**).
- All design notes come from one organization, the Silph Arena. Needs 4 and 6 depend on it.
- [#370] is from this project's team. I did not count it as independent evidence.
- Most issues have no reactions. The counts show independent reports, not the number of people who agree.
- The Studio status is from source code and four CLI checks. I did not operate the desktop window.

[#17]: https://github.com/pvpoke/pvpoke/issues/17
[#18]: https://github.com/pvpoke/pvpoke/issues/18
[#25]: https://github.com/pvpoke/pvpoke/issues/25
[#27]: https://github.com/pvpoke/pvpoke/issues/27
[#28]: https://github.com/pvpoke/pvpoke/pull/28
[#39]: https://github.com/pvpoke/pvpoke/issues/39
[#54]: https://github.com/pvpoke/pvpoke/issues/54
[#72]: https://github.com/pvpoke/pvpoke/issues/72
[#78]: https://github.com/pvpoke/pvpoke/issues/78
[#95]: https://github.com/pvpoke/pvpoke/issues/95
[#99]: https://github.com/pvpoke/pvpoke/pull/99
[#116]: https://github.com/pvpoke/pvpoke/issues/116
[#136]: https://github.com/pvpoke/pvpoke/issues/136
[#137]: https://github.com/pvpoke/pvpoke/issues/137
[#161]: https://github.com/pvpoke/pvpoke/pull/161
[#171]: https://github.com/pvpoke/pvpoke/issues/171
[#173]: https://github.com/pvpoke/pvpoke/pull/173
[#176]: https://github.com/pvpoke/pvpoke/issues/176
[#178]: https://github.com/pvpoke/pvpoke/issues/178
[#224]: https://github.com/pvpoke/pvpoke/pull/224
[#240]: https://github.com/pvpoke/pvpoke/issues/240
[#257]: https://github.com/pvpoke/pvpoke/issues/257
[#263]: https://github.com/pvpoke/pvpoke/issues/263
[#264]: https://github.com/pvpoke/pvpoke/issues/264
[#276]: https://github.com/pvpoke/pvpoke/issues/276
[#278]: https://github.com/pvpoke/pvpoke/issues/278
[#279]: https://github.com/pvpoke/pvpoke/issues/279
[#285]: https://github.com/pvpoke/pvpoke/issues/285
[#288]: https://github.com/pvpoke/pvpoke/issues/288
[#338]: https://github.com/pvpoke/pvpoke/issues/338
[#342]: https://github.com/pvpoke/pvpoke/issues/342
[#349]: https://github.com/pvpoke/pvpoke/pull/349
[#351]: https://github.com/pvpoke/pvpoke/issues/351
[#363]: https://github.com/pvpoke/pvpoke/issues/363
[#369]: https://github.com/pvpoke/pvpoke/issues/369
[#370]: https://github.com/pvpoke/pvpoke/pull/370
[#389]: https://github.com/pvpoke/pvpoke/issues/389
[#400]: https://github.com/pvpoke/pvpoke/issues/400
[#401]: https://github.com/pvpoke/pvpoke/issues/401
[#402]: https://github.com/pvpoke/pvpoke/pull/402
[wiki]: https://github.com/pvpoke/pvpoke/wiki/Creating-New-Cups-&-Rankings
[Lunar]: https://web.archive.org/web/20230801045227/https://silph.gg/updates/lunar-cup-meta-development-notes
[Commander]: https://web.archive.org/web/20231208231541/https://silph.gg/meta-insights/commander-cup-meta-notes
[Nemesis]: https://web.archive.org/web/20230801013031/https://silph.gg/updates/nemesis-cup-development-notes
[Obsidian]: https://web.archive.org/web/20230801013032/https://silph.gg/updates/obsidian-cup-development-notes
[Factions]: https://web.archive.org/web/20230728051648/https://silph.gg/factions-development-notes
