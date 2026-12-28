# Change the Willpower rules

An organizer can compare the original ban with two eligible Gardevoir forms.

## Sub-features

- `preview` switches two saved runs on the home page.
- `revision` checks both saved drafts.
- `unpin` checks the previous run after you remove a pin.
- `flip` checks a change in the winner.

## How to get to it (user POV)

Open **Start tutorial**, **Try it in Studio**, or **Lift the Gardevoir ban** under **Tutorials**. In Studio, select **Willpower Cup** under **Examples**. Select it again to reset the cup.

## Driving it with Playwright and Rune

Preconditions: Use the Willpower Cup example with one shield and zero energy.

- Run `node site/check.mjs`. Select **Allowed** and then **Banned**. Expect 336 forms and then 334. Compare the two table captures.
- Run `pnpm test`. In **Gardevoir example**, select **Both** and **Charm**. Run the rankings. Search for `gardevoir`. Check ranks 20 and 32 in `charm.png`. The second entry in `history.json` must be the parent of the first.
- Open **Compare**. Select **Pin current run**, then **Use recent runs**. Check `unpin.png` for 334 previous forms, 336 current forms, and two **New** rows. In `first-unpin.png`, there is no previous run.
- Keep Charm pinned. Run Confusion, then run Charm twice. Select **Use recent runs**. Check `recent.png` for a change from rank 155 to rank 20. The repeated run must keep Confusion as the previous result.
- Compare `win.json` with `flip.json`. After **Confusion**, **Compare**, and **Flips**, Shadow Gardevoir loses to Shadow Murkrow by 248 to 751. It won by 778 to 221 with Charm.
- Run `node site/fixtures.mjs`. Both lists must match the CLI reports. The second list shows the first five ranks and the two Gardevoir forms.

## Gotchas

A pinned baseline changes the comparison. Select **Use recent runs** before the second run. Keep Mega forms out.
