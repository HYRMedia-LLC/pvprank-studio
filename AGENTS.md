# Work on PvPRank Studio

Read [the product requirements](PRODUCT.md) and [the roadmap](ROADMAP.md) before a change.
Use [the architecture](ARCHITECTURE.md) to find the owner of the behavior.
Obey [the coding standards](CODING_STANDARDS.md).
Keep all approved capabilities in the 1.0 plan.

## Make a change

1. Select one result that a designer can observe.
2. Add a failing test or record a reproducible failure.
3. Change the owner of the behavior. Keep the desktop client and CLI on the same Rust operations.
4. Run the relevant checks in [the verification plan](VERIFICATION.md).
5. Record the evidence and any untested behavior in the pull request.

Use Simplified Technical English for documents and plans. Open pull requests ready for review.
Keep each change independently verifiable. Do not mark a partial milestone complete.

When a change affects a user instruction, update the [public guides](site/content/guides.ts).
Use the [Studio verification skill](.agents/skills/verify/SKILL.md) to check the affected steps and results.

## Protect the public build

Use public dependencies with pinned versions. Keep the build independent of private services.
Never copy proprietary source, tokens, private datasets, or local account details into this project.
Retain license notices for redistributed code and data.
Use local fixtures for automated publication tests. Never publish a real cup during a test.

Game data flows PvPoke → `pvpoke-engine` → `pvprank` → Studio. For stale data, start at the first link that is behind.
Keep combat changes in the public engine. Compare results before updating the engine pin.
Preserve raw evidence, data identities, and simulation settings with a result.
Explain a changed score with a fixture. Do not hide missing data behind a default score.
