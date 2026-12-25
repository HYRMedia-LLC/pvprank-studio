# Update the built-in game data

A maintainer can move the built-in game data to the data that PvPRank uses.

## Sub-features

- `check` finds a different file and writes nothing.
- `update` writes only the files that changed.
- `removed` names the files of a cup that PvPoke removed.
- `download` checks the byte-order mark, the trim, and a removed cup in the Rust download.

## How to get to it (user POV)

Run `node scripts/update-official.mjs --check`, or without `--check` to write. Add `--latest` to use the data commit that PvPRank has now.

## Driving it with a terminal

Preconditions: The first two steps make no network request.

- Run `.agents/skills/verify/scripts/data-update.mjs`. Check `data-update.log`: no change gives exit code 0. `--check` gives exit code 1 for a stale file and does not write it. The update restores its bytes. A removed cup gives exit code 1 and the names of its two files.
- Run `cargo test --locked -p studio-exchange --lib live::`. `the_built_in_copy_has_the_files_of_the_shipped_download` gives the download a game master with a byte-order mark, then a source without Mountain Cup.
- For the real download, make a disposable checkout. The script has no option for another directory. This step reads public files from PvPRank and PvPoke.

```sh
copy="$(mktemp -d)" && git archive HEAD | tar x -C "$copy"
(cd "$copy" && CARGO_TARGET_DIR="$OLDPWD/target" node scripts/update-official.mjs)
diff -r data "$copy/data"
rm -r "$copy"
```

## Gotchas

A difference in `official/leagues.json` alone usually means that PvPRank has newer lists, not that the script is wrong. Run the script of the base commit in the same way and compare the two results.
Never run the update in your checkout only to verify it. It changes the built-in data, and thus the ranks and the fixtures.
The first step replaces `cargo` with a stand-in, so only the second and third steps check the download.
