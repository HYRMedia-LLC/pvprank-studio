# Roadmap to 1.0

Every item below belongs to the first public release.
The repository is public during development. Development builds are for tests.
A checked item requires evidence in the [verification plan](VERIFICATION.md).
A partial implementation keeps its item open.

## Dependencies

The native host and public battle engine can advance independently.
The rules model supplies the same legal pool to both paths.
Team analysis requires the battle engine and the roster rules.
Publication requires the service contract. The release requires all paths.

| ID | Depends on | Result and exit check |
| --- | --- | --- |
| A | Public engine and Rune adapter | Build the desktop client and CLI. Reproduce the same cup on both. |
| B | A | Save a project. Import a cup, explain eligibility, revise the rules, and export a copy without data loss. |
| C | A | Complete a 3v3 battle in the public Rust engine. Replay switches, faints, and the final outcome. |
| D | B | Rank the full legal pool. Compare movesets, shields, IVs, and energy across revisions. |
| E | B, C, D | Simulate blind teams, preview, and best-of-three series. Report uncertainty and lead recovery. |
| F | D, E | Model adaptation. Validate balance diagnostics on historical cups and document the limits. |
| G | F | Evaluate edits and generate cups. Preserve all locked rules and show verified tradeoffs. |
| H | B, D | Prepare a private PvPRank draft. Compare rankings. Publish or replace a test format with explicit confirmation. |
| I | F, H | Import tournament observations. Compare roster usage and results with earlier predictions. |
| J | B, G | Test game data changes, AI assistance, and sandboxed extensions without compromising offline use. |
| K | A through J | Verify installers, updates, public documentation, accessibility, privacy, and recovery. |

## Milestone status

The [project guide](PROJECTS.md) describes milestone B. The [verification plan](VERIFICATION.md#b-protect-a-project)
links to the checks. The archive stores the inputs for the current analysis. Later milestones add saved experiments and results.

- [x] **A.** Pin the native dependencies. Integrate the Rust engine. Test a local change in both clients. See the [native replay](scripts/smoke.mjs) and [engine cases](crates/analysis/tests/willpower.rs).
- [x] **B.** Add the project library, SQLite history, branches, local snapshots, and portable archives.
- [x] **B.** Implement nested filters, form exceptions, roster limits, factions, points, and eligibility explanations.
- [x] **B.** Support PvPoke exchange, community formats, CSV, rulesheets, reports, and search strings.
- [ ] **C.** Complete the team battle lifecycle in the public engine. Verify it independently.
- [ ] **D.** Add full rankings, the matchup matrix, the inspector, sensitivity tests, and scenario comparisons.
- [ ] **D.** Bound concurrent work. Test progress, pause, resume, cancellation, caches, and memory limits.
- [ ] **E.** Add lineups, strategy profiles, series adaptation, reproducible samples, and recovery estimates.
- [ ] **F.** Compare simulated, curated, and observed fields. Detect cycles, dominant cores, and weak counter pools.
- [ ] **F.** Calibrate the experimental health score. Publish the assumptions, data, and validation results.
- [ ] **G.** Optimize rules and generate alternatives from structured objectives and natural language.
- [ ] **H.** Verify account permissions, drafts, server rankings, review, public links, updates, and unpublishing.
- [ ] **I.** Import tournament feedback and publish selected balance reports without private notes.
- [ ] **J.** Compare hypothetical patches with official game data. Restore any pinned snapshot.
- [ ] **J.** Support optional local and remote AI providers, opt-in diagnostics, and example WebAssembly extensions.
- [ ] **K.** Complete all nine workspaces, keyboard navigation, accessible charts, themes, and independent experiment tabs.
- [ ] **K.** Pass the release checks for the native application, standalone CLI, and signed updates.

## Release rule

Record the commit, fixtures, commands, and results for each completed check.
Keep a failed or untested item open. Do not publish 1.0 while an item is open.
