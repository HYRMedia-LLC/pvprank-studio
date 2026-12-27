# Projects in Studio 0.3.16

## Import a PvPRank format

Use **Formats & history** → **PvPRank**. Only **Browse public formats**, **Refresh formats**, a public list entry, or **Preview** requests a format from pvprank.win.
The [game data check](SIMULATION.md#game-data) is separate. It sends no cup data.
Use a direct public format link without a query, or enter its slug. The preview shows the eligible count for the local game data.
Select **Back** to keep the current draft. **Open local copy** starts an unsaved draft. You can undo this change.

For offline use, import a UTF-8 JSON file of up to 4 MiB, or paste its text in **Import rules**. Use a [format](examples/pvprank.json) with a name and rules,
a set with `formatName` and `rules`, or the rules object alone. Studio reads the name and rules.
It omits descriptions, remote IDs, results, and account data. It stops if a rule or form is unknown.

Studio uses the CP and level limits, type lists, exceptions, bans, Shadow and Mega settings, and stat product rule.
Studio calculates the [official rankings](SIMULATION.md#official-rankings) for these rules. The matchups start with one shield per side.
Roster checks apply team restrictions to six members. The defaults permit one form per Pokédex number and at most one Mega or Primal.
A team limit can change the Mega count. Use **Rule tools** → **Advanced** to inspect the converted rules.

## Make a copy

1. Select **Formats & history**. Select **Community**.
2. Select **Gymbreakers Invitational Season 7**. Studio opens an unsaved copy from the current game data.
3. Select **Save revision**. Open **Formats & history** again to see the local ID and time.
4. Change the rules. Select **Run rankings** and **Save revision**.
5. To make another branch, open the first revision. Change a rule and save again.
6. Open **Formats & history**. Select **Export**, then **Studio project**.
7. On the other computer, select **Formats & history**, then **Import rules** and **Choose a file**.

Studio assigns new IDs on import. It keeps the selected revision, parent links, dates, and rules.
The JSON file includes all branches of one project, their game data, its source, and its license.
The file omits account data and local paths. It does not include computed rankings.
Run the rankings again after import.

A project can contain up to 256 revisions, including branches. At this limit, select **Save as new project** to keep the next edit in a separate project.
In the CLI, omit `--parent` for the new project. The file size limit is 64 MiB.
Studio checks the version, checksums, engine, method, snapshot, and revision tree before it saves a copy.
The revisions of one format can use different game data. Studio must support the engine and the method of each revision. The checksum detects changed data.
It cannot identify the author. An invalid import leaves the library unchanged.

## Check a rule

1. Open **Willpower Cup**. Select **Rule tools**, then **Explain**.
   The Gardevoir ban excludes the regular and Shadow forms.
2. Select **Advanced**. Set the level limit. Select **Load example** and **Apply rules**.
   The example excludes Legendary Pokémon. It limits the roster to one Shadow form.
3. Select **Roster**. Enter six names or form IDs, and three of them for one battle. Separate them with commas.
   You can also use the six highest ranks from the last run.
4. Select **Check roster**. Read the point total and each violation.
   An empty selection checks only the six registered forms.
5. Close the sheet. Select **Run rankings** to apply the new eligibility filter to the field.
   Roster rules apply to combinations of Pokémon. They do not remove individuals from the rankings.

The advanced editor accepts the contents of the `advanced` object in [the example](examples/roster.json).
The optional groups are `eligibility`, `roster`, and `selected`.
Set `statProductFloor` to true to apply the league minimum stat product.
Set `expandExceptions` to true to apply a base form exception to Shadow and XS forms when Shadows are allowed.
A PvPRank import sets `expandExceptions`. Studio then ranks the cup as a custom format, also when its rules are the same as a league.

| Filter | Example or value |
| --- | --- |
| Group | `{"and":[{"type":"dark"},{"not":{"tag":"shadow"}}]}`. Use `or` to allow any match. Nest up to 16 levels. |
| Identity | `form` matches an exact ID. `baseForm` also matches its Shadow and XS forms. `species` matches the same Pokédex number. `family` includes related evolutions. Each takes a form ID. |
| Type and tag | `type` matches either type. `typeCount` takes 1 or 2. `tag` takes a game data tag such as `mega` or `alolan`. |
| Origin | `generation` takes 1 to 9. `dex` takes an inclusive range such as `[1,151]`. `stage` uses the engine value from 0 to 3. |
| Moves | `move` takes a move ID such as `COUNTER`. `moveType` takes a type. Both check available moves. |
| Investment | `xl` is true if the default build exceeds level 40. `cost` gives the second Charged Attack cost in Stardust. `distance` gives the buddy distance in km. |

Each roster or selection has its own rules. Use `limits` to set a minimum or maximum number of matches.
A `points` entry has a filter and a cost. Studio applies the first match to each member. An unmatched member costs `floor` points (default zero).
Costs can include fractions. Set `uniqueDex` to true to allow only one form per Pokédex number.
Set `budget` to limit the total. Set `noSharedTypes` to true to prohibit type overlap.
For `factions`, specify a list of type lists. All members must match at least one type in the same list.

## Add many bans or exceptions

Use **Find or paste Pokémon** for one form or for a list. Commas, semicolons, and line breaks separate the names.
Studio accepts names and form IDs in any case, and words such as Shadow or Alolan before or after the name.
Settle each unclear name before you add it. Studio does not add a guess.

**Quick add** contains groups from the game data and the first ranks of the official league list.
Studio gets this list from PvPRank with the game data. The list does not depend on your rules. A second press of the same button changes nothing.
Studio adds each form to the list, so you can edit it and publish the cup. Forms in later game data do not join the list.
On **Exceptions**, a group follows the **Shadow** and **Mega** switches. A form that you name does not.

For the CLI, use `quick-add FILE` with `--names`, `--group`, `--species`, `--family` or `--top`.

## Choose an export

| Output | Contents |
| --- | --- |
| Studio project | Saved revisions, branches, rules, and the game data of the revisions |
| PvPoke JSON | Compatible Custom Rankings settings. Studio stops if the export would omit a rule. |
| Rankings CSV and Matrix CSV | One row per form in the order of the Overall ranking. A form without a rank comes last. Attacker rows and opponent columns identify the direction of each battle. |
| Rulesheet and Balance report | Markdown with each rule in words, then the revision or unsaved state, snapshot, engine, and exact rules. The report includes one-on-one results. |
| GO search | **Copy search** copies the search. It filters CP and Pokédex numbers, and hides Shadow Pokémon if the cup has none. Check each form and roster in Studio. |
| Save licenses | Studio and PvPoke notices and the game data source |

For the CLI, use `community gymbreakers` to get a draft. Use `save FILE` to get a revision ID.
Use `save FILE --parent ID` to save a branch. Use `export-project ID` to write a project to standard output.
Use `import-project FILE` to copy a project into the current library.
