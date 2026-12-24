# PvPRank Studio product requirements

<!-- impeccable:product-schema 1 -->

## Platform

adaptive

## Positioning

Studio lets an organizer test a tournament rule against every eligible form in a local copy of the game data. The organizer can trace a change in rank to a specific matchup. The desktop app and CLI use the same Rust operations.

## Operating Context

Organizers use Studio on macOS, Windows, and Linux. The host supplies the window controls, file dialogs, and keyboard shortcuts. A cup can start with a league choice, a saved revision, an example, or an imported file. A designer can compare drafts offline and decide which revision to share.

## Evidence on Hand

- Compare [Willpower Cup](examples/willpower.json) with [the Charm revision](examples/charm.json). The [reference results](site/results.json) show the change from 334 to 336 eligible forms.
- Use [the roster example](examples/roster.json) to check team restrictions. Use [Nightfall Cup](examples/pvprank.json) to check import of PvPRank rules.
- The [desktop replay](scripts/smoke.mjs) compares the displayed rankings with CLI results. The [roadmap](ROADMAP.md) distinguishes current features from the 1.0 plan.

## Product Principles

- Keep a local draft separate from the published cup.
- Check individual eligibility and roster legality separately.
- Preserve the inputs and evidence for each result. Mark a result when its inputs change.
- Show the cost of a proposed rule change, including the species that leave the field. The organizer chooses which edits to keep.

## Product Purpose

PvPRank Studio helps a Pokémon GO tournament organizer decide which cup rules to publish. The organizer can test a change, inspect the affected matchups, and compare the results with a previous revision.

This document defines the first public release, version 1.0. The [roadmap](ROADMAP.md) gives the order of development. The [verification plan](VERIFICATION.md) defines the release checks.

## Users and access

Format designers and tournament organizers are the primary users. Players can also inspect rankings, compare movesets, and test rosters.

Studio is a free, MIT-licensed desktop application for macOS, Windows, and Linux. The desktop application and the command-line interface use the same local analysis. A local project requires no account, subscription, or network connection.

Studio has no advertising. Anonymous diagnostics require consent. Connections to PvPRank and external AI providers are optional. The service controls access to its hosted functions.

## The decision to publish

An organizer can start with a blank format, copy an existing cup, import PvPoke settings, or generate candidates from a design brief. The organizer keeps the original rules as a baseline.

1. Choose a league, a competition format, and balance objectives.
2. Set eligibility rules and roster restrictions. Lock the rules that define the cup.
3. Check which forms qualify and why. Test complete rosters separately.
4. Run the rankings. Inspect the likely field of opponents, called the meta.
5. Investigate a warning. Compare the affected matchups under different assumptions.
6. Test a proposed change in a separate revision. Check what improves and what gets worse.
7. Export the rules or publish the selected revision to PvPRank.
8. After the event, compare the forecast with tournament data. Keep the original forecast for reference.

## Projects and revisions

A project holds the format, revisions, named experiments, objectives, notes, simulation history, and publication links. Each experiment starts from a specific revision. Changes to a draft leave previous results intact.

Each run records its inputs. These include the rule revision, game data snapshot, engine version, analysis settings, meta source, and random seed where applicable. A saved result identifies the run that produced it.

Studio follows the game data of PvPRank without an update of the application. The desktop app checks at the start and each five minutes. The CLI checks before a command that uses game data. Studio keeps the last download for work without a connection. If there is none, it uses the built-in copy. The check sends no account data and no cup data.

Each revision records its game data, so the revisions of one format can use different game data. New battle rules in PvPoke can need a new Studio version. Studio then shows a warning, because its ranks can be different from PvPRank. An organizer can compare snapshots, restore an earlier one, or test hypothetical moves, stats, and releases in a project copy.

## Format rules

### Individual eligibility

The basic editor supports type filters, named exceptions, bans, and switches for Shadow and Mega forms. The advanced editor supports nested **AND**, **OR**, and **NOT** groups.

| Rule | Choices |
| --- | --- |
| League | Combat power cap and level cap |
| Type | Allowed and excluded types, one type, two types, or a specific pair |
| Pokémon | Individual forms, species, regional forms, alternate forms, and evolution families |
| Category | Legendary, Mythical, Ultra Beast, Shadow, and Mega |
| Evolution and origin | Evolution stage, generation, and Pokédex number range |
| Moves | Available moves and move types |
| Investment | XL Candy requirement, second Charged Attack cost, and buddy distance |

A species ban selects the standard and Shadow forms by default. The designer can change the selection before application. A named exception can admit a Pokémon outside the allowed types. The editor shows each affected form and the rule that determines its status.

An exception cannot make an unavailable form legal in the selected game data. A hypothetical snapshot can change availability. A move filter checks which moves a Pokémon can learn. A simulation setting selects the moves it uses in battle.

### Roster restrictions

The primary format is **show six, pick three**. Each player sees the opposing roster of six and selects three Pokémon. In **blind three**, each player selects three without seeing the opposing lineup. Both formats support single games and best-of-three series.

Roster rules can set a point budget, require a type, prohibit shared types, or limit members of a group. A faction rule can require the whole roster to fit one set of types. The organizer can specify a different restriction for the three selected Pokémon.

A Pokémon can qualify for the cup and still make a particular roster illegal. Studio reports both decisions. A roster violation identifies the conflicting members and the applicable rule.

## Evidence for a rule change

Studio ranks all eligible forms. A poor result in another cup cannot exclude a form. The designer can select a simulated meta, edit a list of expected opponents and weights, or use observed tournament data. Each report identifies its source.

| Analysis mode | Decision |
| --- | --- |
| Quick | Which candidates and matchups need closer inspection after an edit? |
| Standard | Does the finding persist across shield and starting energy scenarios? |
| Comprehensive | Does the finding persist across movesets, individual values, team selections, and play strategies? |

The [simulation model](SIMULATION.md) covers one-on-one battles, full three-on-three battles, and tournament series. Studio estimates how the meta changes as players adapt. It reports stable results and repeated cycles.

The [balance report](ANALYSIS.md) separates three questions.

- **Dominance.** Which species or pairs force other players to spend roster slots on narrow counters?
- **Rock-paper-scissors risk.** How often do likely opponents produce severe, persistent matchup disadvantages? A counter cycle alone is insufficient evidence.
- **Recovery.** How often does a team recover from a poor lead in a complete battle?

The report includes diversity, viable species, roster flexibility, sensitivity to assumptions, and uncertainty. Each score links to its inputs and calculation. The overall health score carries an **Experimental** label until calibration against historical cups supports its use.

## Objectives and recommendations

The designer selects **Competitive**, **Diverse**, **Accessible**, **Anti-RPS**, or **Custom** objectives. The designer can set priorities, target ranges, and preferences for few rule changes. Locked rules apply to every candidate.

The [optimizer](OPTIMIZATION.md) tests type changes, bans, exceptions, and restrictions on Shadow and Mega forms. It also generates complete candidate formats from structured objectives or a natural-language brief. Each candidate must satisfy the locked rules.

Studio tests a candidate against the remaining opponents in the original field, the revised field, and the field after adaptation. It shows newly dominant threats and lost options. If no candidate satisfies the requirements, Studio identifies the limiting constraints. The designer chooses which revision to keep.

## Sharing and extensions

Studio supports portable projects with revision history, PvPoke settings, CSV rankings and matrices, balance reports, tournament rulesheets, and Pokémon GO search strings where possible. The export preview lists any rule that the target cannot express.

PvPRank publication includes a private draft, official rankings, a comparison with local results, a preview, and explicit confirmation. The organizer can update the same public URL, resolve conflicts, restore a revision, or unpublish. Internal experiments and private notes stay local. The organizer selects any public analysis and design notes.

Tournament feedback distinguishes roster registration from battle selection. A roster win rate cannot establish which Pokémon entered the battle.

Version 1.0 also includes an optional AI assistant, a versioned WebAssembly extension interface, and example plugins. The assistant can explain results and propose tests. The local engine checks the proposals. The [integration requirements](INTEGRATIONS.md) define data access and permissions.
