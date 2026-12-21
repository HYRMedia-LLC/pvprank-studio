# Rule recommendations and format generation

Both workflows are 1.0 requirements. The Rust optimizer must work offline.
It uses the same [analysis](ANALYSIS.md) and [simulation](SIMULATION.md) as a manual experiment.

## Quick search

The desktop **Test changes** command and the CLI `optimize` command use the same local search.
Each command ranks the current draft first. If all three [targets](ANALYSIS.md#quick-balance-targets)
are met, the search stops. If cycle exposure is unavailable, the search reports the missing measure.

For each measure, divide the result by the upper limit for **Good**. Subtract one.
Use zero if the difference is negative. Add the three differences. For example, 3.3% cycle exposure
and 55% peak pressure each add 0.1. A value below its limit cannot cancel a gap on another measure.
This sum only sets the search order. It is not a measure of format health.

The search keeps the allowed and excluded types, because they set the theme of the cup.
Each edit bans a high-pressure species, restores a banned species, admits one counter by exception,
or changes the Shadow or Mega rule. A result admits at most three forms by exception
beyond the exceptions in the starting rules.

1. At each step, test up to six single edits. Skip an edit that reverses a previous step.
   Skip a repeated field and a field with fewer than three forms.
2. Rank the full field for each candidate. Keep the same simulation settings.
   Stop at the first result that meets all three targets.
3. Put the smallest sum first. For equal sums, prefer the smallest maximum gap.
   Then prefer more original species, fewer edits and finally the first candidate ID in lexical order.
   Count each Pokédex number once.
4. Compare each result with the best result from all paths. A smaller sum is an improvement.
   If the sum is equal, only a smaller maximum gap is an improvement.
   Continue from the best new result. Keep the other choices for later tests.
5. If no test improves the best result, return to a previous choice.
   Try a different combination of Shadow and Mega rules first.
   Within each group, use the order in step 3. A temporary increase in a gap is permitted.
   Each path starts from its own rules and edit history.
6. Stop if no choices remain. After the first return to a previous choice, stop after
   32 consecutive tests without an improvement. Each improvement resets the count.
   This limit applies to tests across paths. There is no fixed edit limit.

Studio shows the number of completed tests, the number of choices revisited and the best result from all paths.
Studio ranks the edits in a fixed order. The engine can run independent battles in parallel within each ranking.
Select **Stop search** to keep the completed tests. Studio finishes the rankings of the current step first.
It keeps the tests up to the stop and discards the rest of the step.
If you change the draft during a search, Studio discards the results for the old rules.

The search can miss a better combination. A result can improve one measure and make another worse.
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
