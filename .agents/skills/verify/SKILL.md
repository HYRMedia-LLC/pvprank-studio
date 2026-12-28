---
name: verify
description: Drive PvPRank Studio the way a cup designer does, in the Rune desktop app, the Rust CLI and the public website, and keep the proof. Use after a change to the UI, the rules, the analysis, the engine pin, the game data, the guides, a release or a fixture, and before you say that a change works.
---

# Verify PvPRank Studio

The primary surface is the desktop app. The CLI uses the same Rust operations, and the website explains both. Read the [feature map](features/README.md) first. Use a separate checkout for each concurrent build. Run these commands at the repository root.

## Launch

Use Node.js 24 or later. For the desktop replay, use macOS and the [native build tools](../../../README.md#build-the-desktop-application). The site needs no account or database.

```sh
pnpm install --frozen-lockfile
pnpm exec playwright install chromium --only-shell
mkdir -p .proof
export STUDIO_PROOF="$(mktemp -d "$PWD/.proof/run-XXXXXX")"
pnpm run site:build
cargo build --locked --release -p studio-desktop -p studio-cli
```

There is no server to keep alive. Each drive starts the app or the CLI with its own empty profile and stops it.

## Doctor

Run this read-only check after the build, and again after a failed drive. It checks that the site and the CLI have the version, the engine and the game data of this checkout, and that the desktop app exists. `pnpm test` builds both clients again before it drives them.

```sh
.agents/skills/verify/scripts/doctor.mjs
```

Expect `Studio <version> is ready.` A failure names the build that you must make again.

The site driver starts Wrangler on a new loopback port. It checks the HTTP response against the built page before it prints `Ready:`. Never attach to another session.

## Drive

```sh
node site/check.mjs --release
pnpm test
node site/fixtures.mjs
.agents/skills/verify/scripts/cli-proof.mjs
.agents/skills/verify/scripts/data-update.mjs
```

For one feature, use the commands in its feature file. The first command drives Chromium. It checks release assets with a public GitHub request. Omit `--release` for offline checks. Record the missing check. To check an approved deployment, run `node site/check.mjs --live --release`. Neither command deploys the site.

The native test creates an empty profile for each scene group. During work on one feature, run only its group, for example `pnpm test league-ban`. `pnpm test --list` shows the groups. `node site/fixtures.mjs` needs the files of a full run. It sets `PVPRANK_STUDIO_OFFLINE=1`, so Studio uses the built-in game data and makes no data request. Set it also for a manual check against the fixtures, together with `PVPRANK_STUDIO_HOME="$(mktemp -d)"` for an empty profile. Check `launch.png` for the league list and `setup.png` for 501 eligible forms. Check `created.png` for the same count. The test then opens Willpower Cup and waits for 334 forms. It uses the real CLI, SQLite library, and desktop controls. Use only local publication fixtures. Never sign in, stage a draft, or publish a cup during verification.

Compare each changed step with the actual app. The label check also searches the app source for controls outside the replay. A source match cannot prove that a control is visible. Check the order, conditions, and result in the relevant feature file. Fix stale instructions in `site/content/guides.ts`. Extend the [replay](../../../scripts/replay) when the user path changes. A scene uses the element keys of the app, such as `click(1.6, "rule-tools")`, and waits for a key that shows the result.

After a successful replay, review both CLI reports, the data and engine identities, and the screenshots. If a change is intentional, run `node site/fixtures.mjs --update` to refresh the public images and example. Review the diff. Run `node site/fixtures.mjs` and `pnpm run site:check --release` again.

## Evidence

Keep the run directory `$STUDIO_PROOF`. Git ignores `.proof`. The run directory contains the Rune event files, element trees, PNG files, revision history, and raw analysis reports. The `web` or `live` directory contains the browser trace, screenshots, accessibility snapshots, and link report. The `cli` directory has the output of each CLI command, and `cli/summary.json` has the commands, the input, the messages and the exit codes. `data-update.log` has the runs of the data script. Inspect the trace with `pnpm exec playwright show-trace "$STUDIO_PROOF/web/trace.zip"`. Close the trace viewer after review.

Use the real controls and commands, not an internal function. Keep the action and the result: the event file shows the input, and the tree and the image show the state after it. Check also the side effects, such as `history` after a save.

Report the commit, command, exit status, entry point, observed result, and untested paths. For a change that must keep the results, compare the CLI with a build of the base commit and report the number of equal results. For a saved edit, compare the CLI history with the desktop result. For a download, check the target and the received file. Never include local account data in a public artifact.

## Cleanup

The driver closes its own browser and Worker in a final step. The desktop test removes its temporary profiles on success. On failure, inspect the printed profile of the failed group. Copy any missing evidence before you remove only that profile. Stop only processes that you started. The two helper scripts remove their temporary directories also after a failure. Confirm that the proof survived. After a full run, each of these files exists:

```sh
test -s "$STUDIO_PROOF/web/trace.zip" && test -s "$STUDIO_PROOF/web/links.json"
test -s "$STUDIO_PROOF/charm.events" && test -s "$STUDIO_PROOF/charm.png"
test -s "$STUDIO_PROOF/cli/summary.json" && test -s "$STUDIO_PROOF/data-update.log"
```

After the commands of one feature, check only the files of those commands:

- `site/check.mjs` writes `web/trace.zip` and `web/links.json`.
- A scene group writes `<scene>.events` and `<scene>.png` for each of its scenes. `charm` is a scene of the group `revisions`.
- `cli-proof.mjs` writes `cli/summary.json`.
- `data-update.mjs` writes `data-update.log`.

## Helpers

- `.agents/skills/verify/scripts/doctor.mjs` is the read-only check above.
- `.agents/skills/verify/scripts/cli-proof.mjs` drives the CLI features of the map and checks each result. It needs `STUDIO_PROOF`.
- `.agents/skills/verify/scripts/data-update.mjs` drives the data script on a temporary copy of `data`, without a network request. It needs `STUDIO_PROOF`.

To compare with another build, make a CLI of the base commit in a temporary directory. The example uses the commit where the branch started. Then name the cases that must differ. Each other case must be equal, except the engine commit.

```sh
base="$(mktemp -d)" && git archive "$(git merge-base origin/main HEAD)" | tar x -C "$base"
(cd "$base" && CARGO_TARGET_DIR="$base/target" cargo build --locked --release -p studio-cli)
.agents/skills/verify/scripts/cli-proof.mjs --against "$base/target/release/pvprank-studio" --changed import-mega,prepare-mega
rm -r "$base"
```

The case names are the names in `cli/summary.json`. Without `--changed`, each result must be equal. Check that the other binary is a build of the correct commit before you use it.
