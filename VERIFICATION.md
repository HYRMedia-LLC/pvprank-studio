# Release verification

This plan defines the acceptance tests for [version 1.0](ROADMAP.md). It is not a test report.
Record the operating system, architecture, application commit, engine commit, data digest, method version, and commands for each run.
Attach the fixture and observed output. Record a failure or missing result as an open check.

## Development checks

Use the project root. Use an empty test profile. The desktop test creates its own temporary profile.

```sh
pnpm install --frozen-lockfile
pnpm run check
cargo fmt --all --check
cargo clippy --locked --workspace --all-targets -- -D warnings
cargo test --locked --workspace
pnpm test
```

`pnpm run check` finds type errors in the site and in all scripts. It also runs the [release tests](scripts/release/steps.test.mjs) and the
[replay test](scripts/replay/run.test.mjs) with local files.

The native test and the package test set `PVPRANK_STUDIO_OFFLINE=1`. Studio then makes no data request and uses the built-in copy,
so the results do not change with the data of PvPRank. The [CLI test](crates/cli/tests/data.rs) checks this setting.
Before a release, [update the built-in copy](SIMULATION.md#game-data).

The [native test](scripts/smoke.mjs) builds both clients. It drives the Rune application with scripted input.
Its [scene groups](scripts/replay/groups.mjs) are independent. Each group makes its own test profile, and some groups run together.
Use `pnpm test --list` to see the groups and `pnpm test league-ban ban` to run only the groups that you name.
Set `STUDIO_JOBS` to change the number of groups that run together. Run all groups before you open a pull request.
GitHub divides the groups between three macOS jobs with `--shard`, for example `pnpm test --shard 1/3`. The three parts together run each group one time.
On a new profile, it checks that Studio shows the league list before it starts a ranking.
It creates a cup with 501 eligible forms. It opens examples, local revisions, copies, and imports directly.
It checks keyboard selection for bans, removal, exceptions, and the saved appearance.
It compares the ranks and scores of the first seven displayed entries with CLI output. It also checks the raw ratings,
saves two revisions, reopens the latest revision, and replays the complete matrix in the CLI.
The test checks a rule experiment, the simulated field, and a cup with 1,510 forms.
A failed group prints its name, its output, and the directory with its test profile, event files, images, and element trees. The other groups continue.
The test ranks a changed draft from **Balance**. It checks the three target ranges and the grades.
It applies a candidate with more than three edits and checks the result against the CLI.
It adds a condition and compares the number of forms with the CLI. It writes a limit as a sentence and changes the level cap.
It compares a cell of the matchup grid with the CLI matrix, and the open opponents of a core with the CLI command `core`.
It opens the scenarios of a matchup, and compares a selected moveset with a CLI run that has these fixed moves.
It checks that the partners obey a team limit, also after a run that ends on another tab.
It stops a second search during a run and checks that completed trials remain available.
It checks that the optimizer stops without edits when Gymbreakers meets all three targets.
The [parity tests](crates/analysis/tests/parity.rs) calculate nine rankings that PvPRank publishes. Each of the 63 files must be equal byte for byte.
The [team rule test](crates/formats/tests/team_rules.rs) compares the messages and the core advice with each possible team of small random cups.
It also compares the check of a full team with the check of each pick in the engine, for the rules that both have.
The [target tests](crates/analysis/src/targets.rs) check the range limits before rounding.
The [optimizer tests](crates/optimizer/src/lib.rs) check the search order, species counts and stop conditions.
In the seven-form test, the best result with two edits does not lead to the best result with three edits.
Check that Studio bans Genesect, Hoopa and Larvesta. The result must meet all three targets.
One test compares each reported balance with a new analysis of the revised rules. It also checks that no ban is lifted.
The native test checks the edit limit and the stop reason for Willpower Cup.
It also checks the publication preview and saves the required team rules locally.
The test does not send a format to PvPRank.

Use `pnpm run package` to build a local desktop package for the current operating system.
It builds the release binary of `studio-desktop`, runs [scripts/package.sh](scripts/package.sh) on it, and writes the package to `dist`.
Use `--runner <path>` to package a binary that you built before. You can run the script again. It replaces the old package.
macOS needs Xcode, because `actool` compiles the app icon. Windows needs WiX 6. Linux needs `appimagetool`.
To sign the Windows executable and MSI, set `WINDOWS_CERTIFICATE_PATH` to a .pfx file and `WINDOWS_CERTIFICATE_PASSWORD` to its password.
The script uses `signtool` from `SIGNTOOL`, `PATH`, or the newest Windows 10 SDK, and a timestamp from `WINDOWS_TIMESTAMP_URL`.
Without a certificate, the package is not signed.
An ad hoc macOS signature is for local testing only. The [release checks](#k-qualify-a-build) still apply.

### Check the desktop icon

Edit [AppIcon.icon](crates/desktop/assets/AppIcon.icon) in Icon Composer. Check the shield and all three plates
in the default, dark, and tinted previews. Export the default macOS icon at 512 × 512 pixels
to `dist/icon.png`. Convert it to 8-bit sRGB for the window icon on Windows and Linux.
Then make the Windows and Linux package icons from it, and commit all three files.

```sh
sips -m "/System/Library/ColorSync/Profiles/sRGB Profile.icc" dist/icon.png --out crates/desktop/assets/AppIcon.png
scripts/make-icons.sh
```

To check the layered icon on a Mac, use Xcode 26 or later. After the native test, run
`scripts/bundle-macos.sh target/release/studio-desktop "$(mktemp -d)"`.
Check the icon in Finder. The release build uses the same script before notarization.

## Check the public guides

Use the [verification skill](.agents/skills/verify/SKILL.md) and its [feature map](.agents/skills/verify/features/README.md).
After a change to a label, a workflow, or a result, check each affected guide.
Run the native replay with a new `STUDIO_PROOF` directory. Keep the evidence outside the public site.

The pull request checks run the native replay on macOS, and then `node site/fixtures.mjs` on its files. This checks the tutorial results,
the displayed rankings, and the engine and data identities. It checks names in bold against the replay
and the app source. Review any instruction that depends on a remote account separately.

Run `pnpm run site:check --release` to check the pages, links, and package names.
Set `GITHUB_TOKEN` to send the GitHub release request with a token. Without the token, the request uses the hourly limit for unauthenticated requests.
This check uses Chromium and public GitHub release metadata. It does not install the packages.
Use the package checks below for each platform.

Pull requests and pushes check the site against the local build. A new version can pass these checks
before its packages are public. A published release, a manual workflow run, and the deployment command
also check the downloads against GitHub. Publish the release before you deploy its guides.

The [release script](#make-a-release) deploys the site of a new version. For an approved change of the guides between releases,
run `pnpm run site:deploy` with access to the Cloudflare zone. Then run `node site/check.mjs --live --release`.

## A. Reproduce a format change

The following reference uses [the public engine](https://github.com/HYRMedia-LLC/pvpoke-rust/tree/72a8a01f3c8cea17d56ce05aa1d466b5d39be2c3)
and its [game master source](https://github.com/HYRMedia-LLC/pvpoke-rust/blob/72a8a01f3c8cea17d56ce05aa1d466b5d39be2c3/data/SOURCE.json).
The engine ranks the cup with the [custom format method](SIMULATION.md#official-rankings) of PvPRank.
These results describe a controlled simulation. They do not predict tournament use.

1. Start a new project with the Willpower Cup rules and a 1,500 CP limit.
2. Include Dark, Fighting, or Psychic types. Exclude Megas, Gardevoir, Zorua, and Zoroark.
3. Disable the minimum stat product filter. Keep the low performer filter, as PvPRank does.
4. Use the engine's default IVs. For the matchups, use zero energy and one shield on each side.
5. Start each scenario with fresh battle state.
6. Run the baseline. Remove the Gardevoir ban in a copy. Keep the Mega ban.
7. Set both Gardevoir forms to Synchronoise and Triple Axel. Run once with each Fast Attack.
8. Check the Overall ranking against this table. Verify all other movesets stay the same.

| Rules | Fast Attack | Eligible forms | Gardevoir rank | Shadow Gardevoir rank |
| --- | --- | ---: | ---: | ---: |
| Original | No entry | 334 | Banned | Banned |
| Standard Gardevoir only | Charm | 335 | 28 | Banned |
| Both forms | Confusion | 336 | 123 | 155 |
| Both forms | Charm | 336 | 32 | 20 |

Repeat the last row with zero shields. The ranks must not change. Shadow Gardevoir must then lose to Shadow Murkrow by 411 to 588.
Run each case twice. Compare ordered form IDs, movesets, ratings, and rank positions.
Verify the desktop client and CLI agree. Confirm the old result remains available after an edit.
Change one expected count in a disposable copy. The check must detect the change.

## B. Protect a project

Run the development checks above. The [rule tests](crates/formats/tests), [archive tests](crates/library/src/project/tests.rs),
[exchange tests](crates/exchange/tests), and [native replay](scripts/smoke.mjs) cover the following cases.
The replay uses [Willpower Six](examples/roster.json) for the portable copy.

For Windows and Linux packages, run [Native binaries](.github/workflows/binaries.yml) on the release commit.
The [installation test](scripts/test-package.mjs) runs the CLI and checks the packaged desktop tree.
It installs and removes the Windows MSI on a disposable runner. It runs each AppImage with extraction enabled.

The [release script](#make-a-release) collects these packages, and makes and checks the macOS packages.

### Project checks

- Import a cup with a type exception, a Shadow ban, and a level limit. Check the reason for every changed form.
- Test nested conditions, regional forms, ordered point costs, faction membership, and a limit on selected Pokémon.
- Reject a roster of six eligible forms when their combination breaks a rule. Identify the members and rule.
- Type in the advanced rules field. Return adds a line, with or without Shift. Cmd+Return on macOS and Ctrl+Return on other systems add no line. Ctrl+Return on macOS adds a line.
- Export and reimport compatible PvPoke settings. Compare the eligible IDs. Require a warning for a lost roster rule.
- Test malformed data, duplicate IDs, unknown fields, unsafe paths, oversized archives, and missing snapshots.
- Interrupt a save. Reopen the last complete revision. Restore a branch without modifying its parent.
- Export a portable project. Reopen it offline in a clean profile. Check that no credentials or permission grants traveled with it.

## C through F. Establish the evidence

| Test | Required observation |
| --- | --- |
| Team mechanics | Replay traces for switching, lockout, energy, shields, simultaneous faints, replacements, and timeout. Check all three team members. |
| Hidden information | With identical public information and seed, changing the hidden back line cannot affect the first decision. |
| Ranking | Compare the five role rankings and overall results with compatible fixtures. Exclude mirrors from pair statistics. |
| Coverage | Check zero, one, and two equal shields. Keep asymmetric shield and energy scenarios separate. |
| Matrix | Compare cells with individual battle traces. Test 699 versus 300, an exact draw, and a one-point win. |
| Recovery | Swap leads in paired trials. Compare the same teams, strategies, and sample IDs. Report uncertainty and exclusions. |
| Series | Run blind three and show six, pick three. Verify legal lineups, adaptation between games, and the series stop condition. |
| Meta | Test a stable field, a repeating cycle, an unresolved run, and a single-entry field. Retain each round. |
| Diagnostics | Detect a dominant form, a dominant pair, a narrow counter, a persistent cycle, and a cycle that breaks under a shield change. |
| Score | Recompute every component from the saved evidence. Withhold the total when a required component is unavailable. |
| Calibration | Record organizer assessments before fitting thresholds. Publish errors by held-out cup family. Keep unvalidated scores experimental. |

Test the last Willpower Cup case with Charm at each equal shield count.
Annihilape beats Alolan Muk, Alolan Muk beats Malamar, and Malamar beats Annihilape in all three cases.
The cycle with Shadow Gardevoir, Shadow Murkrow, and Metang breaks at zero shields.
Check the edge ratings. Do not infer a format-wide problem from these examples.

## G through J. Check changes and external effects

- Lock one type and one form. Try a ban, an exception, a type change, and a Shadow or Mega rule.
- Check the original, revised, and adapted fields. Reject a candidate that violates a lock. Explain infeasible briefs.
- Reproduce a candidate from its inputs. Run structured generation offline. Test natural language with a local model.
- Use a test service for normal CI. On staging, check sign-in, expired credentials, denied roles, stale versions, retries, and quotas.
- Compare the public URL before and after a failed update. No new rules or notes can appear before confirmation.
- Verify a successful replacement keeps its URL. Test restore and unpublish with a disposable staging format.
- Import the same tournament twice. Preserve the counts. Do not infer battle selections from registered rosters.
- Change a move on a local snapshot. Verify that the original project and official snapshot keep their results.
- Disable external services and diagnostics. Check that analysis sends no requests. Verify what each opt-in sends.
- Test both a local and a remote AI provider. Reject an invalid rule and an attempt to publish without confirmation.
- Run the sample plugins. Reject unknown versions, undeclared capabilities, excess memory, and excessive execution time.

## K. Qualify a build

1. Build on macOS, Windows, and Linux. Install the native package and CLI in clean profiles.
2. Check Windows signing. The [release script](#make-a-release) checks the other signatures, the checksums, and the macOS notarization.
3. Test Apple Silicon, Windows x64, and Linux x64. Advertise Linux ARM64 only after a native pass.
4. Start offline. Complete the reference case. Inspect light and dark themes, keyboard focus, zoom, and accessible chart alternatives.
5. Run concurrent experiments. Cancel one, pause the other, restart, and resume. Compare with an uninterrupted run.
6. Test an interrupted update. Verify that the previous build can reopen its original project.
7. Record cold and warm durations, peak memory, progress response, and cancellation delay on the same machine.
8. Compare the same fixture and work counts with the previous verified build. Investigate regressions before release.
9. [Make the release](#make-a-release). Give the source revision, license notices, and known limits in the release notes.

### Make a release

[scripts/release.mjs](scripts/release.mjs) makes the release, from the CI packages to the check of the live site. Its first lines give the options.
Each step first checks its result, so run the script again after a stop. `--status` shows each step and changes nothing.

Use a Mac with Apple Silicon, Xcode 26 or later, the GitHub CLI, and the App Store Connect CLI. Run `pnpm install --frozen-lockfile`.
Set `APPLE_SIGN_IDENTITY` and `ASC_PROFILE`. The script also needs the Ed25519 private key that matches [the public key](crates/desktop/update-key.hex),
in `~/.config/pvprank-studio/updates-ed25519.pem` or in the file that `STUDIO_UPDATE_KEY` names. Keep it outside the checkout, and store a secure backup.

The script cannot do these steps:

1. On a branch `release/v<version>`, change the version in `Cargo.toml`, `package.json`, `README.md` and `PROJECTS.md`.
   Edit the version in `package.json` by hand. Then run `cargo update --workspace`.
2. If the CLI output or a control changed, update [the package test](scripts/test-package.mjs). The pull request checks run it on the macOS release build, without an installer.
3. Push the branch, open the pull request, and wait for [Native binaries](.github/workflows/binaries.yml). Then run the script.
4. Write the release notes from the text of the previous release. Include the known limits, for example the unsigned Windows packages.
5. Merge the pull request and check out the merged commit. Run the script with `--publish --notes <file>` as an admin. Nobody can move or delete the tag.
6. Get approval for the site. Then run the script with `--deploy`.
7. On each platform, update from an older build. Check the release notes, the running version, a saved project, and that one copy remains.
   Repeat with a canceled download. The earlier build must still work.

The [updater tests](crates/desktop/src/updates/mod.rs) use local fixtures to check release selection,
platform names, signatures, duplicate entries, truncated downloads and changed package bytes.
The [desktop replay](scripts/smoke.mjs) opens the update panel at startup and in a cup without a network request.
