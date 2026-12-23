# Format balance

This document defines the 1.0 analysis contract. All numerical defaults below are experimental. Each report must identify the method version and show the actual settings.

## Evidence

Use the [simulation record](SIMULATION.md) for each result. Keep four quantities separate.

| Quantity | Meaning |
| --- | --- |
| Battle rating | The result for one side of one matchup |
| Rank | A position in an official list: Overall, a role, or Consistency |
| Field weight | The relative frequency assigned to a form in a model |
| Party usage | The fraction of registered battle parties that include a form |

A high rank does not establish frequent use. A party win does not establish that the player selected a particular Pokémon.

### Matchup classes

For each side, the engine calculates the raw rating as follows.

```text
rating = floor(500 × (own remaining HP fraction + opponent lost HP fraction))
```

Use both raw ratings from the same battle. The higher rating wins. Equal ratings give a draw.
The two ratings can sum to 999. Never derive one by subtraction from 1,000.
Use the winner's rating for both display classes.

| Winning rating | Winner | Loser |
| --- | --- | --- |
| Below 550, or a draw | Neutral | Neutral |
| 550 to 699 | Soft win | Soft loss |
| 700 or higher | Hard win | Hard loss |

Keep the exact outcome even for a neutral display class. A rating of 700 after a knockout means at least 40% HP remains.
A winner at 699 and loser at 300 form one soft result. A loss cutoff of 300 would give inconsistent classes.

The **Matchups** tab and the CLI command `core` use these classes. An opponent is open if no member of the core wins against it.
A tie stays open. The count of open opponents describes single battles. It is not a team win rate.
Studio does not make a rank or a score from these counts.
The pairs and the partners that Studio offers obey the [team rules](#team-rules).

Use unadjusted matrix cells for this calculation. Keep the shield bonus in the ranking calculation.
Show remaining HP, energy, shields, and the alternate scenarios that reverse the result. Use a battle trace if the matrix lacks these details.

### Team rules

Studio uses one definition in **Team rules**, **Matchups**, **Balance**, **Optimize**, and the PvPRank proposal.
Some Pokémon break a rule if no full team with all of them can obey it. If the cup cannot fill a team, or no team can obey a rule, the cup has no legal team.
Studio tests each rule by itself, for the six and for the three. Each test, but not the one for shared types, also uses the rule for species.
A team can obey each rule alone and break two rules together. **Check roster** and `check-roster` test a full team.

## Quick balance targets

Use these experimental limits for the selected shield setting.
Measure the strongest 200 forms with equal weights. Measure all forms of a smaller field.
A form is strong if it has many mean points against the full field. The form ID breaks a tie.
Weak forms lose to most opponents by wide margins. If you count them, each open field misses the hard-pair target,
and a small number of bans cannot change the result. The rankings and the forecast still use the full field.

A result of **Good** or **Excellent** meets the target. Apply the limits before rounding.

| Measure | Excellent | Good | Above target | Needs review |
| --- | --- | --- | --- | --- |
| Hard pairs | ≤ 40% | > 40% to 45% | > 45% to 50% | > 50% |
| Peak pressure | ≤ 40% | > 40% to 50% | > 50% to 60% | > 60% |
| Cycle exposure | ≤ 3% | > 3% to 4% | > 4% to 5% | > 5% |

The cycle count depends on the field size. Use cycle exposure for the target.
With fewer than three forms, cycle exposure is unavailable. Do not count this target as met.
Method `quick-v3` uses these rules and the moves of the [official rankings](SIMULATION.md#official-rankings).
Method `quick-v2` used the same limits, but it selected its own moves and ranked the field by one scenario.
Method `quick-v1` also measured all forms and had a limit of 3% for **Good** cycle exposure.
**Compare 0, 1 and 2 shields** and the CLI command `shields` give the measures at each shield count.
The cycle examples come from the 50 highest-ranked measured forms, and each form is in one example. They do not change a measure.
**Variety** counts the species and types of the measured forms. It is not a target.
Do not compare values from different methods. These limits help a designer compare rules. They cannot establish team balance or predict tournament results.

## Field model

Use one entry per legal form. Exclude mirrors from pair statistics. Keep the species ID, form, and selected moveset available in each view.
Sum form weights by Pokédex number for species diversity. Count a species once per party for species usage.

Start with a uniform reference field. Give each form weight `1 / N` for `N` eligible forms.
For a curated field, normalize the designer's nonnegative weights. For an observed field, normalize the counts of party appearances.
Show the original counts, sample dates, unknown IDs, and excluded weight. Reject negative, nonfinite, or all-zero input.

For a simulated field, compute the following response in each round.

1. Give a win one point, a draw half a point, and a loss zero points.
2. For each form `i`, calculate its weighted mean points `w[i]` against other forms. Divide by their total weight.
3. Average over the selected scenarios with their saved weights. Use equal weights for symmetric scenarios by default.
4. Set `response[i] = exp(8 × (w[i] - 0.5))`. Normalize the responses to sum to one.
5. Set the next field to half the current field plus half the response vector.

Keep the curated or observed input intact. Adapt a separate copy. Include every legal candidate in the response, even if its original weight is zero.
Use the first response as the initial prediction. Save each subsequent field and its largest changes.
The prediction estimates adaptation under this rule. It does not measure player behavior.

Use half the sum of absolute weight differences as the distance between fields.
Stop after three successive distances below 0.001, or after 50 rounds.
Check for periods of 2 to 10 rounds. Require three repetitions within 0.001 at each phase and at least one larger adjacent change.
Report each phase of a cycle. If neither test passes, label the run unresolved. Never present the final round alone as a stable field.

## Rock-paper-scissors risk

A rock-paper-scissors cycle has three distinct forms. Each defeats one of the others. The cycle can involve close matches.
Use a separate graph for each equal-shield scenario with zero starting energy.

| Measure | Calculation |
| --- | --- |
| Severity | For each pair, clamp `(winning rating - 500) / 500` to 0 through 1. Use zero for draws. |
| Hard-counter exposure `P` | Weighted mean of the hard-result indicator across unordered pairs. |
| Cycle exposure `C` | Weighted mean across unordered triples. Use the weakest edge severity for a directed cycle and zero otherwise. |
| Persistence | Fraction of scenario weight in which the same directed cycle exists. Report its weakest edge in each scenario. |
| Lead dependence `L` | Absolute difference in team win probability between opposite lead advantages in [paired trials](SIMULATION.md). |

Weight each pair or triple by the product of its form weights. Divide by the sum over **all** distinct pairs or triples, including those without a cycle.
Report the contribution of each edge and cycle. Average `P` and `C` across scenarios only after calculating each graph.
Show asymmetric shield and energy results separately. Report safe-switch availability and recovery alongside the graph.
A single cycle cannot establish that an entire format depends on alignment.

## Dominance and choice

For the initial method, a viable form has at least 0.45 mean points against the field and can enter a legal roster.
Show the cutoff and the forms near it. A low-ranked specialist can be a counter even when its other matchups limit its use.

For each form calculate the following measures.

- `w` is its mean points. `h` is the weighted fraction of opponents it beats hard across scenarios.
- A reliable counter wins in at least two thirds of the scenario weight. List all reliable counters and mark the viable ones.
- `c` is the weight of viable reliable counters divided by all other forms' weight.
- Dominance pressure is `max(0, 2 × w - 1) × (1 + h) / 2 × (1 - c)`.

Report the highest pressure, each form's scenario range, and the number and weight of viable answers.
Also show the pressure of the strongest form of each species and the combined exposure to all its forms.
Check pairs that can share a legal roster. Measure the weight of opponents that at least one member beats.
Show common counters and the change in legal roster choices when the pair is included. Repeat for lineups and rosters.
Coverage alone cannot predict a team win.

## Experimental health score

Use a positive target `T` for diversity. Save it with the project. Calculate each component on the same field and rule revision.

| Component | Value from 0 to 1 |
| --- | --- |
| Diversity | `min(1, effective species / T)`. Effective species is `1 / sum(species weight squared)`. Also show the viable species count. |
| RPS resistance | `1 - (P + C + L) / 3`. |
| Species balance | One minus the highest dominance pressure. |
| Flexibility | Mean fraction of viable, unregistered forms that can replace a roster member without breaking a rule. Average over slots, then sampled legal rosters. |

The score is 100 times the weighted mean of these components. Default to equal positive weights.
Store the weights, formulas, coverage, trial counts, and uncertainty with the score. Round only for display.
Compare scores only with the same method, weights, targets, and trial design. Show each component change even if the total improves.

A roster with no available replacements has zero flexibility. A format with no legal roster fails validation.
An empty denominator, missing matchup, failed run, or unavailable team estimate gives an unavailable metric.
Show the available evidence. Withhold the total if any required component is unavailable. Never redistribute weight to hide missing evidence.

## Calibration

Keep a public collection of historical rules, data revisions, organizer assessments, and reasons for disagreement.
Include healthy, restrictive, centralized, and polarized formats. Reserve entire cup families for independent evaluation.
Choose thresholds on the calibration set. Publish false alarms and missed cases on the reserved set, with sample counts.
Compare with Open Great League and selected cups on a common data snapshot. Preserve original historical snapshots for replay.
Keep the experimental label until the published validation criteria pass. Version any change to a formula or default.
