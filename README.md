# PvPRank Studio

Design a Pokémon GO PvP cup. Test who can enter, how battles change, and which rule changes improve the field.

[Download Studio](https://studio.pvprank.win/download), [read the guides](https://studio.pvprank.win/docs),
or [try the Willpower Cup tutorial](https://studio.pvprank.win/tutorials/willpower).

PvPRank Studio is an open-source desktop project from HYRMedia. It is a native Rust application.
It draws its window with [Rune](https://github.com/anomalyco/rune) and uses the [public Rust engine](https://github.com/HYRMedia-LLC/pvpoke-rust).
Local analysis does not require an account. The optional **Publish** workspace connects to [PvPRank](https://pvprank.win).

## Development status
Version 0.3.17 is a development build. See [Projects](PROJECTS.md) for the rule editor and file formats.
The [roadmap](ROADMAP.md) lists the work that remains for version 1.0.

The development build supports custom rules, local revisions, and one-on-one battles.
You can compare rankings, inspect matchups, and test changes to the rules.
The **Meta** view simulates changes in the field. The **Balance** view measures the strongest 200 forms with equal weights.
Team battles and tournament observations are still in development.

## Use a development package

Check the SHA-256 digest before installation. Keep the examples with the CLI.

| Platform | Installation |
| --- | --- |
| macOS on Apple Silicon | Extract the app ZIP. Drag **PvPRank Studio** to Applications. The CLI, examples, and guides have a separate ZIP. |
| Windows x64 | Open the MSI. Start **PvPRank Studio** from the Start menu. The MSI is unsigned. The CLI has a separate ZIP. |
| Linux x64 or ARM64 | Select the AppImage for your processor. Give it execute permission and run it. Use `APPIMAGE_EXTRACT_AND_RUN=1` if FUSE is unavailable. The CLI has a separate tar archive. |

## Update the desktop application

For versions through 0.2.0, install a newer package from
[GitHub Releases](https://github.com/HYRMedia-LLC/pvprank-studio/releases).
On Apple Silicon, this also applies through 0.3.2. Those versions look for a universal Mac package.
Quit Studio and replace the app in Applications with the Apple Silicon build.

1. Select **Updates** in the status bar of an open cup or in the sidebar if shown at startup. On macOS, you can also select **Software updates** in the **Help** menu.
2. Clear **Include prereleases** if you only want stable versions. Select **Check for updates**.
   Studio looks for a new version only when you request it. The [game data](#game-data) updates automatically.
3. Open **Release notes**. Save any changes to your cup and let active tasks finish.
4. Select **Download and install**. Keep Studio open during the download.
   Studio verifies the signed checksum list and the checksum for your platform.
   Studio offers the newest compatible update on the selected channel. If none is compatible, check **Release notes** for download options.
5. On macOS, select **Restart Studio** after installation. If the button is absent, quit and reopen the app.
   On Windows, follow the installer prompts. On Linux, quit Studio and reopen the same AppImage.

The updater changes the desktop application. It leaves the separate CLI and project files in place.
For release preparation, see [Make a release](VERIFICATION.md#make-a-release).

## Game data

Studio follows the game data of [PvPRank](https://pvprank.win/rankings). You do not install a new version to get new data.

- The desktop app checks at the start and each minute. The CLI checks before a command that uses game data.
- Studio downloads the PvPoke files from GitHub and the league lists from pvprank.win. It sends no account data and no cup data.
- Studio keeps the last download for work without a connection. If there is none, it uses the built-in copy.
- The **Software updates** sheet shows the date and the commit of the data. In the CLI, use `data`.
- New battle rules in PvPoke can need a new Studio version. Studio then shows a warning, because its ranks can be different from PvPRank.

Set `PVPRANK_STUDIO_OFFLINE=1` to prevent the data check and use the built-in copy.

## Build the desktop application

Install Rustup and the native build tools for your platform.
On macOS, install the Xcode command line tools. On Windows, install the Visual C++ build tools.
On Linux, install a C compiler, the XKB development files, Fontconfig, and a Vulkan driver.
The first build downloads the pinned Rust toolchain and public dependencies.

```sh
git clone https://github.com/HYRMedia-LLC/pvprank-studio.git
cd pvprank-studio
cargo run --release -p studio-desktop
```

To run the tests or build the website, also install Node.js 24 or later and pnpm. Then run `pnpm install --frozen-lockfile`.

Select a league, enter a cup name, and choose the eligible types. Select **Create format**.
To start with existing rules, select a cup in the sidebar or choose **Import rules** to paste text or open a file.
Studio opens the cup and runs the rankings. Select **Duplicate** to work on a separate copy.
In **Cup rules**, select **Types** to change eligibility. In **Bans** or **Exceptions**, search by name and select a form.
Select **Conditions** to permit or exclude a category, a generation, an evolution stage or an attack. Each choice shows how many forms it adds or removes.
Select **Team rules** to set limits, point costs and factions as sentences.
**Rankings** shows the [official lists](SIMULATION.md#official-rankings): Overall, five roles and Consistency.
Select a row to see moves and matchups. Select an opponent to see both ratings at 0, 1 and 2 shields.
Select **Back to matchups** to see the list again. Select **Done** to close the details.
**Matchups** compares a group in a grid. Tick up to three Pokémon to see the opponents that this core does not beat.
Use **Choose moves** to set the attacks for a form.
Studio keeps unsaved changes and restores them at the next start.
Change the rules and select **Run rankings**. Open **Compare** to inspect changes.

Open **Balance** to check the results. For closer battles and more counter choices, look for lower values in all three rows.
A hard pair has a winner with a rating of 700 or more. Peak pressure identifies the strongest dominance risk.
Cycle exposure measures the frequency and severity of rock-paper-scissors matchups.
The [experimental targets](ANALYSIS.md#quick-balance-targets) are 45% or less for hard pairs,
50% or less for peak pressure and 4% or less for cycle exposure.
They measure the strongest 200 forms. A smaller cup counts every form.
Check the number of eligible species and the opponents that beat each threat.

Select **Test changes** in **Balance** or **Optimize**. Studio ranks the current draft.
Studio tests each possible edit and combines the best ones, up to 10 edits.
If a result meets all three targets, Studio puts the result with the fewest edits first.
If not, the first result gives the most for its size. If no change is worth its edits, keep the current rules.
Studio never lifts your bans, changes your types, or turns Shadow or Mega forms on.
You can see the best values during the search. Select **Stop search** to keep the completed tests.
Use **Previous**, **Next**, or the alternative menu to compare results.
Check the [search results](OPTIMIZATION.md#quick-search) and the number of original species that remain.
Select **Try & rank** to apply the selected edits, calculate the rankings and compare the results in **Balance**.
The change column uses percentage points. **Compare** shows individual ranks. **Undo** restores the previous rules.
Select **Save revision** to keep the rules. Studio stores revisions in a local SQLite database.
Set `PVPRANK_STUDIO_HOME` to use a different data directory for both clients.

## Import a PvPRank format

1. Select **Formats & history**, then **PvPRank**.
2. Select **Browse public formats** and choose a format. You can also enter a link from [PvPRank](https://pvprank.win/published) or a format slug and select **Preview**.
3. For offline use, select **Import PvPRank JSON** and choose a [format file](examples/pvprank.json) or a rules object. A rankings download does not contain the rules.
4. Check the eligible forms and restrictions. Select **Open local copy** and wait for **Complete**.
5. Select **Rule tools**, then **Roster** to check a team of six. Select **Save revision** to keep the format on this device.

Studio reads the current public rules when you request a format. A change to the public page can prevent an online import.
File import works offline. Import does not send local edits to PvPRank. Studio uses the PvPRank method. A published list can differ if its moves are different or if the game data changed.
See [Projects](PROJECTS.md) for the import rules.

## Publish a new format

The service must support Studio connections and private drafts. Local checks work without the service.

1. Open **Publish**. Check the name, rules and roster limits. If necessary, select **Apply team rules**.
2. Save the revision. Run the rankings if the result is out of date.
3. Select **Sign in with Discord**. Enter the Studio code in your browser. Only approve a request you started.
4. Select **Check connection**. Check the account name. You need Editor access.
5. Select **Stage private draft & rank**. This sends the name and rules and uses a ranking run from your quota.
6. Select **Refresh status**. Compare the ranking on PvPRank with the local Leads list and moves. Use **Preview official rankings** to inspect the set.
   If your local run used the ranking data of a league or an official cup, Studio does not compare the ranks, because PvPRank ranks your format as a custom format. Use the preview to inspect the result.
7. Enter the public URL ending. Select **Review publication**. Check the account, revision and URL before you select **Confirm publication**.

Studio lists eligible forms below the Leads cutoff separately.
Studio blocks publication if the eligible forms differ or a ranking run is active. An edit on PvPRank requires a new review.
Use **Manage format on PvPRank** for changes to an existing publication or to unpublish it.
Access lasts 30 minutes for one new format. **Disconnect** clears local access. The browser keeps its own session.
The local revision keeps the publication link. A portable project excludes this link and all account data.

## Run the CLI

```sh
cargo build --release --locked -p studio-cli
target/release/pvprank-studio data
target/release/pvprank-studio analyze examples/willpower.json
target/release/pvprank-studio compare examples/willpower.json examples/charm.json
target/release/pvprank-studio optimize examples/willpower.json
target/release/pvprank-studio core examples/willpower.json --names "Alolan Muk, Murkrow" --top 12
target/release/pvprank-studio export-pvpoke examples/charm.json > cup.json
target/release/pvprank-studio import-pvpoke cup.json --save
target/release/pvprank-studio published
target/release/pvprank-studio prepare-pvprank examples/willpower.json
target/release/pvprank-studio import-pvprank --published https://pvprank.win/f/battlestadium-christmas-cup-ul > local.json
target/release/pvprank-studio import-pvprank examples/pvprank.json --save
target/release/pvprank-studio history
target/release/pvprank-studio explain examples/roster.json gardevoir
target/release/pvprank-studio check-roster examples/roster.json --roster umbreon,malamar,murkrow,hypno,machamp,medicham --selected hypno,machamp,medicham
target/release/pvprank-studio export rulesheet examples/roster.json > rules.md
```

Exit code 0 means that the command wrote its result, 1 that it failed, and 2 that the arguments are wrong. `check-roster` gives 0 also for an illegal team: read `legal`.
Use `analyze --matrix` to include every raw rating. Each axis follows the order of `report.rows`.
Use `history ID` to write one saved draft. Use `-` for an input file to read JSON from standard input.
Each analysis includes the engine revision, data digest, method, and draft.
Use `data` to write the commit, date and digest of the game data. If the data check fails, the command continues with the last good data and gives the reason on standard error.
The [example drafts](examples) include basic, move, and team rules.

### Current limits

- A type match on either type is sufficient. An empty list permits all types.
  A base ID ban also matches its Shadow and XS forms. An exact ID exception takes priority over exclusions.
- The rankings equal the PvPRank rankings for the same rules, moves and game data.
  A form with a low score in the open league has no rank. Studio lists it last and still tests its matchups.
- Quick analysis uses the selected level cap (default 50), default IVs, no initial energy, and zero to two equal shields.
  The shield setting changes the matchups and the balance. It does not change the rankings.
  Form pressure and hard counters describe one scenario. They cannot establish team balance.
- The forecast starts with equal weights. It retains all rounds, including an unresolved run.
  The [analysis method](ANALYSIS.md) explains each measure. Studio withholds the total health score.
- The optimizer tests species bans, Shadow and Mega bans, and exceptions. It samples up to 48 outside forms.
  It calculates the exact balance of each candidate. It does not search every possible combination of edits.
- PvPoke exchange supports Custom Rankings settings with default movesets enabled,
  and at most 100 move overrides. The low performer filter is always on, as on PvPRank. Unsupported rules cause an error.
  Different game data and default movesets can change rankings on the website.

## What a designer can test

Willpower Cup excludes Gardevoir. Suppose an organizer admits the regular and Shadow forms but keeps Megas out.
Which matchups change? How much does the answer depend on Charm, Confusion, or the number of shields?
The [reference experiment](VERIFICATION.md#a-reproduce-a-format-change) gives the exact inputs and expected results.

## Specification

| Document | Use it to understand |
| --- | --- |
| [Product](PRODUCT.md) | Users, supported formats, and the complete workflow |
| [Design](DESIGN.md) | [Workspaces, interactions, and accessibility](.impeccable/design-full.md) |
| [Architecture](ARCHITECTURE.md) | The Rust engine, desktop client, CLI, and stored data |
| [Analysis](ANALYSIS.md) | Counter cycles, dominance, field models, and experimental scores |
| [Simulation](SIMULATION.md) | Battle mechanics, teams, sampling, and uncertainty |
| [Optimization](OPTIMIZATION.md) | Candidate generation, constraints, and tradeoffs |
| [Integrations](INTEGRATIONS.md) | PvPoke files, PvPRank publication, feedback, AI, and extensions |
| [Roadmap](ROADMAP.md) | Milestones and dependencies for 1.0 |
| [Verification](VERIFICATION.md) | Reproducible checks and release criteria |
| [Coding standards](CODING_STANDARDS.md) | Rules for the authors and reviewers of a change |

## Contribute

For a website change, run `pnpm install --frozen-lockfile` and `pnpm run site:dev`. Open the local URL that Wrangler prints.
Restart the command after an edit. See [Check the public guides](VERIFICATION.md#check-the-public-guides) before deployment.

Run the [development checks](VERIFICATION.md#development-checks) before you submit a change.
Read [the contribution guide](CONTRIBUTING.md) and [the agent instructions](AGENTS.md).
Report a result that you can reproduce in [Issues](https://github.com/HYRMedia-LLC/pvprank-studio/issues).

## License and credit

Studio uses the [MIT license](LICENSE). [PvPoke](https://github.com/pvpoke/pvpoke) and its contributors created the original battle simulator and ranking methods.
The built-in game data has a [source record](data/SOURCE.json) and a [license notice](data/LICENSE-pvpoke.txt).
The [ranking data](data/official) comes from the same PvPoke commit. A download uses the same sources. The [league lists](data/official/leagues.json) come from PvPRank and record each source page.
PvPRank Studio is an independent project. It has no affiliation with Niantic, Scopely, Nintendo, Creatures, GAME FREAK, or The Pokémon Company. Pokémon and Pokémon GO belong to their respective owners.
