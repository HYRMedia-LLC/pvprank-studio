# Review a rule change

An organizer can compare a proposed change with the original balance.

## Sub-features

- `search` checks completed and stopped searches.
- `review` checks the balance comparison and local publication controls.
- `optimize` and `optimize-check` check the edits in the CLI.

## How to get to it (user POV)

Open **Test a rule change** on the home page or in **Tutorials**. In Willpower Cup, select **Test changes** in **Balance** or **Optimize**. In a terminal, run `pvprank-studio optimize <draft>`.

## Driving it with Rune and the CLI

Preconditions: Use the original cup for the full search. The separate Balance test changes the Shadow rule.

- Run `pnpm test`. Under **Optimize**, select **Test changes**. Select **Next**, then **Previous**. Select **Try & rank** for the first result. Check `experiments.png`. Cycle exposure falls to 4.49% with 4 edits. One target passes. The allowed types and the original bans do not change.
- Check `stopped.json` for a completed alternative after **Stop search**. Check `test-edited.json` for the Balance entry point and the text **Strongest 200 of** the eligible forms.
- Check that `search-outcome` has the focus in `search-options.json` and `stopped.json`, `balance-title` in `trial-focus.json`, `trial-saved` in `trial-saved.json`, and `local-revision` in `prepare.json`.
- In a fresh cup, open **Publish**. Check `publish.png` and `prepare.json`. The local check can save a revision. It must not stage or confirm publication.
- Run `.agents/skills/verify/scripts/cli-proof.mjs`. The search with `--max-edits 3 --never-ban medicham` must obey both options. A new analysis of the first result must give its balance, and a ban on a base form must also remove the Shadow form.

## Gotchas

Wait for the search to finish before you compare values. Never approve a sign-in or send a draft. Report remote publication as untested.
