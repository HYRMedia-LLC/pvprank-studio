# PvPRank Studio

Design a Pokémon GO PvP cup. Test who can enter, how battles change, and which rule changes improve the field.

PvPRank Studio is an open-source desktop project from HYRMedia. It uses [Effect UI](https://ui.effect.website/),
[Rune](https://github.com/anomalyco/rune), and the [public Rust engine](https://github.com/HYRMedia-LLC/pvpoke-rust).
Local analysis does not require an account. Organizers will be able to publish approved formats to [PvPRank](https://pvprank.win).

## Development status
Version 1.0 is in development. The documents describe the complete release target.
Follow the [roadmap](ROADMAP.md) for outstanding work. There is no official release yet.

## What a designer can test

Willpower Cup excludes Gardevoir. Suppose an organizer admits the regular and Shadow forms but keeps Megas out.
Which matchups change? How much does the answer depend on Charm, Confusion, or the number of shields?
The [reference experiment](VERIFICATION.md#a-reproduce-a-format-change) gives the exact inputs and expected results.

## Specification

| Document | Use it to understand |
| --- | --- |
| [Product](PRODUCT.md) | Users, supported formats, and the complete workflow |
| [Design](DESIGN.md) | Workspaces, interactions, and accessibility |
| [Architecture](ARCHITECTURE.md) | The Rust engine, desktop client, CLI, and stored data |
| [Analysis](ANALYSIS.md) | Counter cycles, dominance, field models, and experimental scores |
| [Simulation](SIMULATION.md) | Battle mechanics, teams, sampling, and uncertainty |
| [Optimization](OPTIMIZATION.md) | Candidate generation, constraints, and tradeoffs |
| [Integrations](INTEGRATIONS.md) | PvPoke files, PvPRank publication, feedback, AI, and extensions |
| [Roadmap](ROADMAP.md) | Milestones and dependencies for 1.0 |
| [Verification](VERIFICATION.md) | Reproducible checks and release criteria |

## Contribute

Read [the contribution guide](CONTRIBUTING.md) and [the agent instructions](AGENTS.md).
Report a result that you can reproduce in [Issues](https://github.com/HYRMedia-LLC/pvprank-studio/issues).

## License and credit

Studio uses the [MIT license](LICENSE). [PvPoke](https://github.com/pvpoke/pvpoke) and its contributors created the original battle simulator and ranking methods.
Studio is an independent project. Pokémon and Pokémon GO belong to their respective owners.
