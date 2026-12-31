# Battle and tournament simulation

The 1.0 release requires all three analysis modes. Each mode must state what it tested.
The [public Rust engine](https://github.com/HYRMedia-LLC/pvpoke-rust) owns battle mechanics.
Studio owns roster selection, trial design, and [balance analysis](ANALYSIS.md).

## Run record

Each run uses an immutable copy of its inputs. The record identifies the following items.

- Project revision, canonical rules, competition format, and legal form IDs in order.
- Engine commit, game master digest, data source, and any project changes to game data.
- CP and level limits, IVs, movesets, shield counts, starting energy, and scenario order.
- Field source and weights, team strategy versions, model settings, and scoring method.
- Random generator version, seed, trial index range, sampling limits, and stop reason.

Keep results and traces with the record. Flag an older result when the draft changes.
Use the same input identity for the desktop app and the command line.

## Modes

| Mode | Required evidence |
| --- | --- |
| Quick | Show the official rankings. Test all eligible forms with one shield each and zero starting energy. Show individual matchup risk. |
| Standard | Add equal-shield scenarios with zero and two shields each, and energy advantages on both sides. Test alternative competitive movesets. |
| Comprehensive | Add IV distributions, wider moveset tests, team and series simulations, and sensitivity to field weights and strategies. |

The subject and the opponent start with the same settings unless the test explicitly changes them.
Save the actual energy value when a scenario gives an advantage in fast move turns.
Use the five engine categories for the overall ranking. They are leads, closers, switches, chargers, and attackers.
Keep separate results for each symmetric scenario. Do not use a lead rank as an overall rank.

## Official rankings

Studio ranks a cup with the method of [PvPRank](https://pvprank.win/rankings). The two sites must give the same order,
scores and moves for the same rules and game data. Studio must not show a ranking of its own.
The [parity tests](crates/analysis/tests/parity.rs) calculate nine public PvPRank rankings. They compare the SHA-256 digest
of all seven files of each ranking: Overall, Leads, Closers, Switches, Chargers, Attackers and Consistency.

- **Engine rules.** PvPRank differs from PvPoke in two rules. Each cup includes the duplicate Swalot form `swalotm`.
  Aegislash Blade Form and Minior Meteor Form keep the level of the other form, at each CP limit and level cap. Studio selects `Rules::PvPRank` in the engine.
- **League and official cup.** The rules match an open league, a Mega league or an official cup of the game data.
  Studio starts from the PvPoke ranking and moveset overrides of that cup.
- **Custom format.** Studio starts from the PvPoke ranking of the open league, as PvPRank does. It has no hand-set
  opponent weights and no editor scores, so its ranks differ from the ranks of the league.
  A format that you import from PvPRank always uses this method, also when its rules are the same as a league.
- **Rank changes.** If only one of the two runs has the rules of a league or an official cup, Studio also ranks that run as a
  custom format. **Change**, **Compare** and the CLI command `compare` then use the custom ranks of both runs, so each change
  comes from the rules. The rank and the score of the current run stay the same as on PvPRank.
- **Megas in a custom format.** The open league has no Megas. Each Mega gets its moves from the PvPoke ranking of the Mega league
  at the same CP limit, as on PvPRank. PvPoke has no Mega ranking at 500 CP, so the engine selects the moves there.
- **Forms without a rank.** The method omits a form with a low score in the open league. Studio lists the form last, without a rank.
- **Lists without a score.** In a very small cup, one role can have no scores. The method then gives the Overall score 0 to each form,
  in the order of the names. Studio shows no rank and no score for this list, and names the lists that have scores.
- **Shields.** The rankings always include all shield counts. **Matchup shields** changes only the matchups, the balance and the forecast.
  **Compare** keeps the same baseline when only this setting changes.
- **League lists.** **Top 10**, **Top 25**, **Top 50** and **Top 100** use the Overall list that PvPRank publishes for the league.
  This list does not depend on the draft. At CP 500, PvPRank publishes only Little Cup, so Studio uses that list.
- **Little Cup.** PvPRank marks its Little Cup list as stale. The list comes from older data, and public data cannot reproduce it.
  A draft with the Little Cup rules uses the method for official cups with the current data. Its ranks can differ from the PvPRank page
  until PvPRank calculates the list again. This is the only official list in Studio without a parity test.

### Game data

Studio uses the PvPoke files of the data commit that PvPRank uses, and the league lists of PvPRank.
The desktop app checks for a new commit at the start and each minute. The CLI checks before a command that uses game data.
Without a connection, Studio uses its last download. If there is none, it uses the built-in copy in [data](data).
New battle rules in PvPoke can need a new engine. Studio compares its lists for Great, Ultra, Master and Mega Great League
with the PvPRank lists. If a list is different, Studio shows a warning. Install a new Studio version when it is available.

Before a release, update the built-in copy with `node scripts/update-official.mjs --latest`. This command moves
[SOURCE.json](data/SOURCE.json), the game master and [data/official](data/official) to the current data commit of PvPRank.
Without `--latest`, the command uses the commit in SOURCE.json. Add `--check` to compare the files and write nothing.
Then update the digests in the parity tests from the public PvPRank files.
Set `PVPRANK_STUDIO_OFFLINE=1` to prevent the data check and use the built-in copy. The automated tests use this setting.

## One-on-one battles

1. Resolve the cup rules and individual form exceptions. Check the full eligible list against the game data.
2. Test all eligible forms, also a form without an official rank. Mark any unavoidable engine exclusions.
3. Select legal moves for each form. Keep the same moveset against every opponent in a run. Record all overrides.
4. Run the engine in `Force` mode with `RunOptions::matrix` enabled. Use the moves of the official ranking for the custom format.
5. Match matrix rows and columns by ID. Verify that all requested opponents have results. Exclude mirrors from the balance report.
6. Repeat with alternate assumptions, such as other moves, other baits and another order of the charged moves. Report each matchup reversal and each change in rank or warning.

The engine's `Auto` mode selects moves and returns neutral cells. Those cells cannot support balance claims.
Preserve the engine's order within an overall run. A battle can change the form or moves in the shared list.
Start each independent experiment with fresh state. Give each independent run its own list.
See the engine's [usage guide](https://github.com/HYRMedia-LLC/pvpoke-rust/blob/72a8a01f3c8cea17d56ce05aa1d466b5d39be2c3/docs/usage.md).

### Willpower Cup reference case

Use engine commit `72a8a01f3c8cea17d56ce05aa1d466b5d39be2c3` and its bundled game master.
Copy Willpower Cup into a custom cup at 1,500 CP and level cap 50. Remove only the Gardevoir ID ban.
Keep the bans on Megas, Zorua, and Zoroark. Use the engine's default IVs and the [custom format](#official-rankings) method.
Give both Gardevoir forms Synchronoise and Triple Axel. The cup has 336 eligible forms and 247 ranks.

| Fast move on both forms | Shadow Gardevoir Overall rank |
| --- | --- |
| Confusion | 155 |
| Charm | 20 |

With Charm, Shadow Gardevoir beats Shadow Murkrow with a rating of 778 at one shield each.
With no shields, Shadow Murkrow wins with 588. These results test moveset and shield sensitivity.
They do not establish usage, full team outcomes, or grounds for a ban.

## Complete battles and series

The pinned engine's [single battle loop](https://github.com/HYRMedia-LLC/pvpoke-rust/blob/72a8a01f3c8cea17d56ce05aa1d466b5d39be2c3/src/battle/simulated.rs#L81-L93) stops at the first faint or time limit.
The 1.0 team mode requires a public engine extension. A sequence of independent duels cannot substitute for a team battle.

For show six, pick three, validate both registered rosters of six. Apply point budgets, group limits, faction rules, and other roster restrictions.
Each player sees the opposing roster before choosing three. Keep the selections hidden until the battle reveals them.
For blind three, hide the opposing lineup before play. Prevent strategies from reading hidden moves, reserves, or random outcomes.

Preserve HP, energy, team shields, switch timers, and queued actions according to the active battle rules.
Resolve legal switches, forced replacements, simultaneous faints, form changes, and the battle clock.
Record turn actions and the reason the battle ended. Test elimination, timeout, and draw cases.
For best of three, retain registered rosters and revealed information. Reset battle resources between games.
Stop at two wins or the agreed series limit. Record the draw and replay policy.

Compare aggressive and conservative shield use, switch advantage, energy management, sacrificial swaps, safe switches, and adaptive counterplay.
Save strategy parameters and the probability of each strategy. Evaluate both player positions.

### Recovery and lead dependence

Use a fixed lead test with one shield each and zero energy. Classify a matchup by its raw display band.
For each independent roster pair, test paired orders of the same three Pokémon on each side.
Keep the focal side, moves, strategy, and random stream design fixed. Compare favorable and unfavorable leads for that side.
Exclude neutral leads from this comparison. Record how many pairs permit both conditions.

Give a team win one point, a draw half a point, and a loss zero points.
Calculate the mean points per condition within each matched pair. Average the signed differences across independent pairs before taking the absolute value.
Report the signed difference too. Report wins after an unfavorable lead divided by all games with an unfavorable lead.
Report the same recovery measure for series after an unfavorable first lead.
For safe switches, repeat the losing lead with each legal substitute. Show the change in recovery probability for each choice.
If no qualifying trial exists, report insufficient evidence.

## Sampling and execution

Draw legal rosters from a recorded distribution. Save rejection counts and the sampling method.
An independent trial includes every paired order, side swap, and game in its series. Never count these related outcomes as independent samples.
Use the same trial identifiers for comparable revisions. Record unmatched trials separately.

Set a maximum trial count, a target error, and a fixed sequence of checkpoints before a run.
For a mean of independent trial values in `[a,b]`, one conservative interval has half-width

```text
(b - a) × sqrt(log(2 × M × K / alpha) / (2 × n))
```

Here `n` counts independent trials, `M` counts planned estimates, and `K` counts planned checks.
The default `alpha` is 0.05. Use bounds of −1 and 1 for paired differences.
Check the target only at the saved checkpoints. Stop when all required estimates meet it or the budget ends.
Show unresolved intervals. This interval describes sampling error under the model. It omits model error.

Derive a separate random stream for each trial index. Merge results in index order.
Respect CPU and memory limits. Cache complete matrices by their battle inputs, including list order and engine version.
Pause at a checkpoint. Resume with the next unfinished trial. Keep a canceled report incomplete.
A repeat with the same trial indices and inputs must give the same results at any worker count.
