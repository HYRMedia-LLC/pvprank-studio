# Prepare a publication

An organizer can check a cup for PvPRank and correct its team rules before a connection.

## Sub-features

- `publish` and `prepare` check the preview, **Apply team rules**, and the local revision.
- `publish-blocked` checks a rule that PvPRank cannot hold.
- `publish-kept-name` checks a limit with the name `restricted`, which PvPRank keeps for its own rules.
- `publish-free-name` checks that the name `restricted picks` is permitted.
- `prepare-mega` and `prepare-restricted` check the same refusal in the CLI.

## How to get to it (user POV)

Open a cup and wait for **Complete**. Select **Publish**. In a terminal, run `pvprank-studio prepare-pvprank <draft>`.

## Driving it with Rune and the CLI

Preconditions: The doctor check passes. Do not sign in. These steps make no publication request.

- Run `npm test -- publish`. The replay selects **Team rules**, then **Add a limit**, and adds Steel. It types `restricted` in **Name (optional)** and opens **Publish**. `publish-kept-name.png` must show **PvPRank cannot hold this cup** and `PvPRank keeps the limit name "restricted" for its own rules. Give the limit another name.` There must be no **Sign in with Discord** button.
- The replay does the same with `restricted picks`. `publish-free-name.png` must show **Apply team rules** and **Sign in with Discord**.
- Check `prepare.png` after **Apply team rules** and **Save revision locally**. The CLI command `history` must have the draft of `prepare-pvprank`.
- Run `.agents/skills/verify/scripts/cli-proof.mjs`. `prepare-mega` and `prepare-restricted` must have exit code 1 and an empty output in `cli/summary.json`. `prepare-valid` must keep the name of the limit.

## Gotchas

A name with a capital letter, such as `Mega`, is permitted. Studio removes the spaces around a name before the check.
A new limit is open after you add it. A click on it closes the editor and hides the name field.
Never sign in, stage a draft or publish a cup. Report the remote steps as untested.
