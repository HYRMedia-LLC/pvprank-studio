# Studio architecture

Studio runs an analysis on the computer that owns the project. A network connection is optional.
This document specifies the 1.0 design. The [roadmap](ROADMAP.md) identifies the work that remains.

## Component owners

| Component | Owns | Can depend on |
| --- | --- | --- |
| `site/` | Public guides, download links, and the Willpower Cup example | Effect UI HTML renderer, the desktop type colors, and verified local results |
| `crates/desktop` | The window, its state and views, files, keychain, menus, updates, and background jobs | Rune, Rune Kit, application services |
| `crates/cli` | Command arguments, progress on stderr, and machine-readable results on stdout | Application services |
| `crates/formats` | Rule validation, conditions, eligibility reasons, team rules, the rules in words, and import fidelity | Public game data and the engine |
| `crates/analysis` | Scenario plans, field models, results, group and core matchups, alternate moves, baits and ways to play, diagnostics, and score explanations | Formats and the engine |
| `crates/optimizer` | Search, rule changes, objective comparisons, and candidate evidence | Formats and analysis |
| `crates/library` | SQLite transactions, project history, unsaved work, immutable snapshots, and cache eviction | Versioned records |
| `crates/exchange` | Community formats, CSV, Markdown, search previews, and license notices | Formats and analysis |
| Integration adapters | PvPRank publication, usage data, optional AI, and extension permissions | Public service contracts |
| [pvpoke-rust](https://github.com/HYRMedia-LLC/pvpoke-rust) | Combat mechanics, action selection, full team battle state, and scenario rankings | Its own public dependencies |

Each row describes a responsibility. Introduce a package when the first caller needs it.
Both clients call the same Rust operations. Keep scoring, legality, and battle calculations out of the view.

The check of a full team stays in `crates/formats`, although the engine has `teamrules`. The engine check answers for one pick and gives
the first broken rule. Studio reports each broken rule of the full team, and it reads conditions that the engine pools cannot hold.
The [team rule test](crates/formats/tests/team_rules.rs) compares the two checks on random teams, so a changed rule in one of them fails.

## Public website

The build renders one HTML file per route in `dist/site`. Cloudflare Workers serves the files at
`studio.pvprank.win`. The [guide list](site/content/guides.ts) supplies the links and page contents.
The example switches between two saved CLI results. It does not run a second battle engine.
The [verification skill](.agents/skills/verify/SKILL.md) checks the guides against the desktop app and CLI.

## Native host

The desktop app is one Rust binary. [Rune](https://github.com/anomalyco/rune) draws the window, and Rune Kit supplies the controls.
Pin the Rune revision in `Cargo.toml`. The binary links the public Rust library.
A user does not need a web server or a separate engine installation.

The `Studio` state in `crates/desktop/src/studio` holds the open format, its results, the text fields, and the panes.
Event handlers in the views call its methods directly. Each view in `crates/desktop/src/ui` is a function of the state.
A long operation runs on a worker thread and sends its result back through the app handle. The UI thread never waits for a battle.
Only one ranking or optimizer job runs at a time. The optimizer stops at the next safe point when the designer selects **Stop search**.
Each rule change increments a version. Studio discards a late result for an earlier version.

### Quick analysis in the development build

The CLI writes the optional numeric matrix in rank order. Each row and column uses the same form ID.
The desktop app keeps the matrix from the analysis in memory and reads ratings from it directly.
The inspector reads both directions of a matchup independently.

## Records and identity

| Record | Required information |
| --- | --- |
| Project | ID, display name, active revision, experiments, and optional PvPRank link |
| Revision | ID, parent, title, creation time, canonical rules, objectives, locks, and notes |
| Snapshot | Source, version, content digest, game data, and optional local patch |
| Run specification | Revision, snapshot digest, engine revision, method version, scenarios, field, movesets, IVs, strategies, seed, and limits |
| Result | Run identity, coverage, raw ratings, rank entries, estimates, uncertainty, and warnings |
| Candidate | Parent revision, exact edit, objective changes, constraint checks, and before and after run identities |
| Publication | Local revision, service format ID, remote version, public URL, and published ranking set |

Use canonical species and form IDs. A translated name is a label.
Preserve order in priority rules, point costs, actions, and lineups. Sort only sets with no order.
Use a digest of canonical inputs for cache identity. A timestamp or display name cannot identify a result.

A revision is immutable. Save an edit as a child. A restore also creates a child.
Record the parent of a proposed edit before an analysis starts.
If the project changes during the run, retain the result with its original parent.
Require an explicit choice before applying it to a different revision.

## Data and storage

1. Follow the data commit that PvPRank gives with its rankings. The desktop app checks at the start and each minute.
   The CLI checks before a command that uses game data. Download the PvPoke files of that commit from GitHub and the league lists from pvprank.win.
   Send no account data and no cup data. Install new data only while no analysis runs.
2. Validate a new download before use. Keep the last valid download for work without a connection.
   Use the built-in copy if there is no download or if the built-in copy is newer. Record the upstream commit and digest.
3. Record the game data of each revision. The revisions of one format can use different game data.
4. Compare the lists of the engine for Great, Ultra, Master and Mega Great League with the lists of PvPRank for each new data commit.
   If they are different, show a warning. New battle rules in PvPoke can need a new engine and a new Studio version.
5. Store hypothetical edits as a patch over the original snapshot. Label all derived output.
6. Save the revision and its relations in one SQLite transaction. Apply schema migrations in order.
7. Keep rebuildable results separate from project data. Remove unreferenced cache entries first.
8. Back up the database before a migration. The copy has the old schema version in its name, for example `studio.v3.sqlite3`. Refuse to write a newer, unknown schema.

A portable project contains its history, inputs, provenance, and selected reports. The file can have up to 64 MiB.
Support a complete offline export with pinned data. Exclude credentials, host paths, and private account state.
[Integrations](INTEGRATIONS.md) defines the exchange rules.

## Analysis jobs

A job moves from queued to running. It can pause at a completed unit of work.
A paused job can resume with the same inputs. Completion, cancellation, and failure are terminal.
Save progress by scenario, matrix partition, or sampled series. Resume only if all input digests match.
Do not publish a partial result under a complete cache key.

Use a bounded Rust worker pool. Give each worker an independent battle state.
The engine can change moves and forms during a scenario. Preserve reference ordering within a ranking run.
Parallelize independent scenarios or samples only after a comparison with the serial reference.
Use stable sample IDs and a deterministic reduction order. Record the seed and any early stop.
A resource budget limits active workers and memory. The scheduler can defer expensive jobs.
Cancellation stops new work and releases resources after the current safe boundary.

## Interfaces and trust

Validate external input at the application boundary. Return a field path and a reason for invalid input.
Reject unknown rules that would change eligibility. Preserve safe metadata during a round trip.
Keep credential handling in the operating system. Never include credentials in a project, trace, or crash report.
Require a separate user action for every publish, replacement, or unpublish operation.

The public build must work without a private repository or account.
Changes to shared combat mechanics and to the shared parts of the team rules start in the public engine. Pin the reviewed revision in Studio.
PvPRank runs a separate Rust service. The [rankings must be equal](SIMULATION.md#official-rankings) for the same inputs. The parity tests use its public files.
Its private code, data, and credentials stay outside this repository.

## Decisions

| Choice | Reason | Check |
| --- | --- | --- |
| Native Rust app on Rune | A local run can work offline without a server process, and the view calls the Rust operations without a bridge. | Run a clean installation without a network connection. |
| One Rust implementation for both clients | A project should produce the same results in automation and on screen. | Compare normalized output for identical inputs. |
| Immutable revisions and a separate result cache | A game update must not change an old decision. | Restore a revision after an update and rerun it. |
| Server-generated public rankings | Players need the exact rankings that PvPRank will serve. | Review the service result before the public page changes. |
