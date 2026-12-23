# Rule recommendations and format generation

Both workflows are 1.0 requirements. The Rust optimizer must work offline.
It uses the same [analysis](ANALYSIS.md) and [simulation](SIMULATION.md) as a manual experiment.

## Quick search

The desktop **Test changes** command and the CLI `optimize` command use the same local search.
Each command ranks the current draft first. If all three [targets](ANALYSIS.md#quick-balance-targets)
are met, the search stops. If no team can obey one of the [team rules](ANALYSIS.md#team-rules), or the cup has too few Pokémon, no search starts.
The CLI gives the stop reason `noRoster` and tells why in `problem`.
Each result has enough Pokémon for a team, and for the minimum and maximum limits. It counts species if a team can use each species one time.
Point budgets, factions and shared types are not part of the check of a result. No team rule changes a measure.

For each measure, divide the result by the upper limit for **Good**. Subtract one.
Use zero if the difference is negative. Add the three differences. For example, 4.4% cycle exposure
and 55% peak pressure each add 0.1. A value below its limit cannot cancel a gap on another measure.
This sum only sets the search order. It is not a measure of format health.

A battle result does not depend on the other forms in the field. Studio ranks the current field
and the possible exceptions one time. It then calculates the exact balance of each candidate from these battles.

An official cup has its own moves for some forms. Each edit makes the cup a [custom format](SIMULATION.md#official-rankings),
so the candidates use the moves of a custom format. The starting balance uses the moves of the official cup.
If an edit gives the rules of a league or an official cup, Studio analyzes that candidate with the official moves.
Thus the starting balance is equal to the value in **Balance** before the edit, and the candidate is equal to the value after it.

The search keeps all rules of the designer. It never lifts a ban, changes a type, or turns the Shadow or Mega rule on.
Each edit bans one species, bans all Shadow or all Mega forms, or admits one form by exception.
Set the maximum number of edits, from 1 to 10. Select **Keep Shadow forms** to leave out the ban of all Shadow forms.
Add names to **Never ban** to protect them. A name also protects its Shadow form, but not from the ban of all Shadow forms.
The CLI has the same options: `--max-edits`, `--keep-shadows`, and `--never-ban`.
The search samples up to 48 forms outside the field. A result has up to 10 edits and up to three new exceptions.

1. Test each single edit. A ban must remove one of the strongest 200 forms.
   An exception must not admit a form that a ban or another rule keeps out.
   Skip a field that the search already tested, unless the edits allow different exceptions.
   Skip a field without a legal roster.
   Add the same edits to the best results of the previous step.
   The second step tests about 10,000 pairs, which is each pair in a cup with up to 100 single edits.
   Each later step runs about 1,000 tests.
2. Put the smallest sum first. For equal sums, prefer the smallest maximum gap.
   Then prefer more original species and finally the first candidate ID in lexical order.
   Count each Pokédex number once.
3. Stop at the first step with a result that meets all three targets. A result with one edit, or with two edits in a cup with up to 100 single edits, has the fewest possible edits of these types.
4. Stop after the maximum number of edits. Subtract 0.02 for each edit from the decrease in the sum.
   Recommend the result with the largest difference. If no difference is above zero, keep the current rules.

Studio shows the recommended result first. Its name is **Best** only if it meets more targets than the draft.
If not, its name is **Smaller gap**. The other alternatives show the best result for each number of edits.
Studio omits an alternative if the starting rules or fewer edits give an equal or smaller sum.
The report gives the number of tested candidates and the stop reason.
Select **Stop search** to keep the completed tests. The best result up to the stop remains available.
If you change the draft during a search, Studio discards the results for the old rules.

The search can miss a better combination. A result can improve one measure and make another worse.
Studio shows the change of each measure, and the forms and species before and after.
**Effect of each edit** compares the result with the same result without that edit.
The effects do not add up to the total change, because one edit changes the effect of another.
Check each change and the number of original species that remain. Select **Try & rank** to change the draft.
The full 1.0 search requirements follow.

## Inputs

A search starts with rules, a game data snapshot, objectives, and a simulation budget.
A designer can start from an existing format or a structured brief.
An optional assistant can convert a written brief to the same fields. Show the interpretation before the search.

Each rule has one of three states.

| State | Effect on the search |
| --- | --- |
| Locked | Every candidate must preserve the rule and its required effect. |
| Preferred | Show and count each departure from the preference. |
| Free | The optimizer can change the rule within the search limits. |

For example, a locked ban on Megas must survive an explicit species exception.
Check the resulting legal forms and roster constraints after each edit.
A target can be mandatory or a preference. Record its unit, direction, and acceptable range.
Reject incompatible requirements with an explanation.

## Objectives

| Preset | Primary objective | Additional evidence |
| --- | --- | --- |
| Competitive | Reduce lead dependence and dominance pressure. | Compare recovery and roster flexibility. |
| Diverse | Increase effective diversity and the viable species count. | Check species and form concentration. |
| Accessible | Reduce the share of viable choices that need costly investments. | List XL, special moves, regional availability, and unlock costs separately. |
| Anti-RPS | Reduce hard-counter and cycle exposure. | Check safe switches and recovery after a lost lead. |
| Custom | Use the designer's targets, priorities, and limits. | Show the contribution of every objective. |

For accessibility, define a qualifying build and a list of cost conditions.
Count a species as costly only if each qualifying build meets at least one cost condition.
Report the count divided by the viable species count. Mark missing availability data as unknown.
Count each type, species, form, or roster constraint changed from the starting rules. Display this edit count with every candidate.

## Search

1. For a revision, simulate the unchanged format first. Save its report and the list of affected matchups.
2. For generation, construct legal starting formats from the brief. Check that at least one complete roster is possible.
3. Try single edits first. Ban or restore a species, or permit a specific form outside the allowed types. Keep the type rules.
4. Test Shadow and Mega policies, targeted counters, and roster limits. Keep distinct alternatives that meet all mandatory conditions.
5. Combine promising edits within the budget. Skip repeated combinations using canonical rules and the complete input identity.
6. Use Quick runs to sort candidates. Run the selected verification mode on each finalist and its baseline with equivalent settings.
7. Keep separate alternatives when one improves diversity and another requires fewer edits. Show the disadvantages of each.

Use a deterministic order for equal results. Save the seed, evaluated candidates, rejected constraints, and stop reason.
A search that exhausts its budget can report that it found no solution. Only a proof or exhaustive search can establish that none exists.

## Tests for a recommendation

Evaluate each change against three fields.

| Field | Question |
| --- | --- |
| Existing | How do the surviving choices perform against the same opponents? Use the original weights on the common legal set. Normalize again. |
| Initial | What happens when players can select new entrants? Recalculate the first response across the full legal set. |
| Adapted | What happens after successive responses? Test each phase of a recurring cycle. |

Report the weight removed from the existing field and the IDs of new entrants.
If no opponents remain in common, mark the direct comparison unavailable.
Compare the original and changed formats in their respective initial and adapted fields.
For a new format without a baseline, report absolute results against the brief. Never invent an improvement.

Change movesets, IVs, energy, shield use, and field assumptions in separate trials.
Validate finalists on fresh trials independent of the search. Use paired differences where the same trial is legal on both sides.
Report each objective's range and the worst regression. Flag new dominant species or cores even if total health improves.

- **Consistent** means the primary objective improves in every required test and all mandatory limits hold.
- **Conditional** means improvement depends on an assumption. Name it and show the counterexample.
- **Inconclusive** means evidence is missing or sampling uncertainty includes no change.

Use the saved minimum improvement for each objective. For sampled results, require the entire interval to clear that margin.
Exclude candidates that fail a mandatory condition. Never promote an untested proposal as a recommendation.
An assistant can explain the evidence. It cannot change computed results or apply a rule.

## Decision record

Show the exact rule change, affected forms, comparison fields, new threats, objective changes, uncertainty, and links to the decisive battles.
Save an accepted candidate as a new revision. Preserve the original and its results.
Keep rejected experiments and private notes local. [Publication](INTEGRATIONS.md) requires a separate action.
