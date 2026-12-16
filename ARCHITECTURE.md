# Studio architecture

Studio runs an analysis on the computer that owns the project. A network connection is optional.
This document specifies the 1.0 design. The [roadmap](ROADMAP.md) identifies the work that remains.

## Component owners

| Component | Owns | Can depend on |
| --- | --- | --- |
| `app/` | Effect UI model, messages, commands, subscriptions, and Rune views | Typed host services |
| `site/` | Public guides, download links, and the Willpower Cup example | Effect UI HTML renderer, shared display values, and verified local results |
| `crates/desktop` | Native windows, host calls, files, keychain, and job events | Effect Rune, application services |
| `crates/cli` | Command arguments, progress on stderr, and machine-readable results on stdout | Application services |
| `crates/formats` | Rule validation, eligibility reasons, roster limits, and import fidelity | Public game data and the engine |
| `crates/analysis` | Scenario plans, field models, results, diagnostics, and score explanations | Formats and the engine |
| `crates/optimizer` | Search, rule changes, objective comparisons, and candidate evidence | Formats and analysis |
| `crates/library` | SQLite transactions, project history, immutable snapshots, and cache eviction | Versioned records |
| `crates/exchange` | Community formats, CSV, Markdown, search previews, and license notices | Formats and analysis |
| Integration adapters | PvPRank publication, usage data, optional AI, and extension permissions | Public service contracts |
| [pvpoke-rust](https://github.com/HYRMedia-LLC/pvpoke-rust) | Combat mechanics, action selection, full team battle state, and scenario rankings | Its own public dependencies |

Each row describes a responsibility. Introduce a package when the first caller needs it.
Both clients call the same Rust operations. Keep scoring, legality, and battle calculations out of the view.

## Public website

The build renders one HTML file per route in `dist/site`. Cloudflare Workers serves the files at
`studio.pvprank.win`. The [guide list](site/content/guides.ts) supplies the links and page contents.
The example switches between two saved CLI results. It does not run a second battle engine.
The [verification skill](.agents/skills/verify/SKILL.md) checks the guides against the desktop app and CLI.

## Native host

Use [Effect UI](https://ui.effect.website/) for the TypeScript component model.
Use [Effect Rune](https://github.com/just-be-dev/effect-rune) to render the components in Rune.
Pin the adapter, its Rust host, the Rune revision, and the Effect version together.
The native host links the public Rust library. A user does not need a web server or a separate engine installation.

Commands send validated requests to Rust. The UI thread never waits for a battle.
The UI owns selection, open panes, and unsaved edits. The Rust service owns job state and durable results.
Return a request identifier with each result. Discard late results for a different revision or a superseded request.

### Quick analysis in the development build

The CLI writes the optional numeric matrix in rank order. Each row and column uses the same form ID.
The desktop host encodes each rating from 0 to 1,000 as two base-36 digits.
It sends one string per row. This keeps the full field within the JavaScript heap limit.
The inspector decodes only the selected matchups. It reads both directions independently.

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

1. Bundle an attributed game master with the application. Record its upstream commit and digest.
2. Validate a new download before it enters the local store. Keep the last valid snapshot on failure.
3. Pin each project to a snapshot. Compare changes on a copy before updating the project.
4. Store hypothetical edits as a patch over the original snapshot. Label all derived output.
5. Save the revision and its relations in one SQLite transaction. Apply schema migrations in order.
6. Keep rebuildable results separate from project data. Remove unreferenced cache entries first.
7. Back up the database before a destructive migration. Refuse to write a newer, unknown schema.

A portable project contains its history, inputs, provenance, and selected reports.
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
Changes to shared combat mechanics start in the public engine. Pin the reviewed revision in Studio.
PvPRank runs a separate Rust service. Compare compatible inputs and report measured differences.
Its private code, data, and credentials stay outside this repository.

## Decisions

| Choice | Reason | Check |
| --- | --- | --- |
| Native Rune host with a direct Rust binding | A local run can work offline without a server process. | Run a clean installation without a network connection. |
| One Rust implementation for both clients | A project should produce the same results in automation and on screen. | Compare normalized output for identical inputs. |
| Immutable revisions and a separate result cache | A game update must not change an old decision. | Restore a revision after an update and rerun it. |
| Server-generated public rankings | Players need the exact rankings that PvPRank will serve. | Review the service result before the public page changes. |
