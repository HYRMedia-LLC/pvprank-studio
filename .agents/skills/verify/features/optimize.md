# Review a rule change

An organizer can compare a proposed change with the original balance.

## Sub-features

- `search` checks completed and stopped searches.
- `review` checks the balance comparison and local publication controls.

## How to get to it (user POV)

Open **Test a rule change** on the home page or in **Tutorials**. In Willpower Cup, select **Test changes** in **Balance** or **Optimize**.

## Driving it with Rune

Preconditions: Use the original cup for the full search. The separate Balance test changes the Shadow rule.

- Run `npm test`. Under **Optimize**, select **Test changes**. Select **Next**, then **Previous**. Select **Try & rank** for the first result. Check `experiments.png`. Hard pairs fall to 57.37%. One target passes. The allowed types do not change.
- Check `stopped.json` for a completed alternative after **Stop search**. Check `test-edited.json` for the Balance entry point.
- In a fresh cup, open **Publish**. Check `publish.png` and `prepare.json`. The local check can save a revision. It must not stage or confirm publication.

## Gotchas

Wait for the search to finish before you compare values. Never approve a sign-in or send a draft. Report remote publication as untested.
