# PvPRank Studio

Design a Pokémon GO PvP cup. Test who can enter, how battles change, and which rule changes improve the field.

PvPRank Studio is an open-source desktop project from HYRMedia. It uses [Effect UI](https://ui.effect.website/),
[Rune](https://github.com/anomalyco/rune), and the [public Rust engine](https://github.com/HYRMedia-LLC/pvpoke-rust).
Local analysis does not require an account. Organizers will be able to publish approved formats to [PvPRank](https://pvprank.win).

## Development status
Version 0.1.0 is a development build. See [Projects](PROJECTS.md) for the rule editor and file formats.
The [roadmap](ROADMAP.md) lists the work that remains for version 1.0.

The development build supports custom rules, local revisions, and one-on-one battles.
You can compare rankings, inspect matchups, and test changes to the rules.
The **Meta** view simulates changes in the field. The **Balance** view uses equal weights.
Team battles, tournament observations, and direct publication to PvPRank are still in development.

## Use a development package

Check the SHA-256 digest before installation. Keep the examples with the CLI.

| Platform | Installation |
| --- | --- |
| macOS on Apple Silicon or Intel | Extract the universal app ZIP. Drag **PvPRank Studio** to Applications. The CLI, examples, and guides have a separate ZIP. |
| Windows x64 | Open the MSI. Start **PvPRank Studio** from the Start menu. The MSI is unsigned. The CLI has a separate ZIP. |
| Linux x64 or ARM64 | Select the AppImage for your processor. Give it execute permission and run it. Use `APPIMAGE_EXTRACT_AND_RUN=1` if FUSE is unavailable. The CLI has a separate tar archive. |

## Build the desktop application

Install Node.js 24 or later, npm, Rustup, and the native build tools for your platform.
On macOS, install the Xcode command line tools. On Windows, install the Visual C++ build tools.
On Linux, install a C compiler, the XKB development files, Fontconfig, and a Vulkan driver.
The first build downloads the pinned Rust toolchain and public dependencies.

```sh
git clone https://github.com/HYRMedia-LLC/pvprank-studio.git
cd pvprank-studio
npm ci
npm start
```

Studio opens the Willpower Cup example. Select **Formats & history** to make a new cup,
open a saved revision, or exchange PvPoke Custom Rankings settings.
In **Cup rules**, select the type list or the ban count to edit eligibility. Select **Done** to return.
Select a row in **Rankings** to see moves and matchups. Select an opponent to see both ratings.
Select **Back to matchups** to see the list again. Select **Done** to close the details.
Use **Choose moves** to set the attacks for a form.
Change the rules and select **Run rankings**. Open **Compare** to inspect changes.

Use **Optimize** and **Test changes** to run a small set of experiments.
Select **Try edit** to apply one change to the draft. Run the rankings again to see the full result.
Select **Save revision** to keep the rules. Studio stores revisions in a local SQLite database.
Set `PVPRANK_STUDIO_HOME` to use a different data directory for both clients.

## Import a PvPRank format

1. Select **Formats & history**, then **PvPRank**.
2. Select **Browse public formats** and choose a format. You can also enter a link from [PvPRank](https://pvprank.win/published) or a format slug and select **Preview**.
3. For offline use, select **Import PvPRank JSON** and choose a [format file](examples/pvprank.json) or a rules object. A rankings download does not contain the rules.
4. Check the eligible forms and restrictions. Select **Open local copy**, then **Run rankings**.
5. Select **Rule tools**, then **Roster** to check a team of six. Select **Save revision** to keep the format on this device.

Studio reads the current public rules when you request a format. A change to the public page can prevent an online import.
File import works offline. Studio does not send local edits to PvPRank. Local rankings can differ from published scores.
See [Projects](PROJECTS.md) for the import rules.

## Run the CLI

```sh
cargo build --release --locked -p studio-cli
target/release/pvprank-studio analyze examples/willpower.json
target/release/pvprank-studio compare examples/willpower.json examples/charm.json
target/release/pvprank-studio optimize examples/willpower.json
target/release/pvprank-studio export-pvpoke examples/charm.json > cup.json
target/release/pvprank-studio import-pvpoke cup.json --save
target/release/pvprank-studio published
target/release/pvprank-studio import-pvprank --published https://pvprank.win/f/battlestadium-christmas-cup-ul > local.json
target/release/pvprank-studio import-pvprank examples/pvprank.json --save
target/release/pvprank-studio history
target/release/pvprank-studio explain examples/roster.json gardevoir
target/release/pvprank-studio check-roster examples/roster.json --roster umbreon,malamar,murkrow,hypno,machamp,medicham --selected hypno,machamp,medicham
target/release/pvprank-studio export rulesheet examples/roster.json > rules.md
```

Use `analyze --matrix` to include every raw rating. Each axis follows the order of `report.rows`.
Use `history ID` to write one saved draft. Use `-` for an input file to read JSON from standard input.
Each analysis includes the engine revision, data digest, method, and draft.
The [example drafts](examples) include basic, move, and roster rules.

### Current limits

- A type match on either type is sufficient. An empty list permits all types.
  A base ID ban also matches its Shadow and XS forms. An exact ID exception takes priority over exclusions.
- Quick analysis uses the selected level cap (default 50), default IVs, no initial energy, and zero to two equal shields.
  Form pressure and hard counters describe one scenario. They cannot establish team balance.
- The forecast starts with equal weights. It retains all rounds, including an unresolved run.
  The [analysis method](ANALYSIS.md) explains each measure. Studio withholds the total health score.
- The optimizer tests up to two high-pressure bans, the first ban removal, Shadow and Mega changes,
  and changes to the allowed types. It samples up to 48 outside forms to find a possible counter.
  It ranks the full revised field for each distinct candidate. It does not search every possible edit.
- PvPoke exchange supports Custom Rankings settings with default movesets enabled,
  the low performer filter disabled, and at most 100 move overrides. Export requires one shield.
  Unsupported rules cause an error. Different game data and default movesets can change rankings on the website.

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

Run the [development checks](VERIFICATION.md#development-checks) before you submit a change.
Read [the contribution guide](CONTRIBUTING.md) and [the agent instructions](AGENTS.md).
Report a result that you can reproduce in [Issues](https://github.com/HYRMedia-LLC/pvprank-studio/issues).

## License and credit

Studio uses the [MIT license](LICENSE). [PvPoke](https://github.com/pvpoke/pvpoke) and its contributors created the original battle simulator and ranking methods.
The bundled game data has a [source record](data/SOURCE.json) and a [license notice](data/LICENSE-pvpoke.txt).
Studio is an independent project. Pokémon and Pokémon GO belong to their respective owners.
