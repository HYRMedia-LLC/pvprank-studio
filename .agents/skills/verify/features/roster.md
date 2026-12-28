# Check a roster

An organizer can replace two Pokémon to satisfy a budget, a Shadow limit, and a team rule.

## Sub-features

- `illegal` checks the point budget, the Shadow limit, and the missing Psychic type.
- `legal` checks the corrected roster and selection.

## How to get to it (user POV)

Open **Fix an illegal roster** on the home page or in **Tutorials**. In Studio, select **Willpower Cup** under **Examples**. Select **Rule tools**, then **Advanced**.

## Driving it with Rune

Preconditions: Keep the initial Willpower rankings for **Use top six from last run**.

- Run `pnpm test`. Select **Load example**, **Apply rules**, **Roster**, **Use top six from last run**, and **Check roster**. Expect **Illegal roster** and eight points in `roster.png`. The budget is six and the limit is one Shadow form.
- Check the message below the total. It must identify the missing Psychic type and name Muk (Alolan), Annihilape, and Annihilape (Shadow). Compare the full message with the tutorial.
- Replace `sableye_shadow` with `metang` and `murkrow_shadow` with `medicham` in **Registered roster of six**. Change **Selected three (optional)** to `muk_alolan,annihilape,metang`. Check again. Expect **Legal roster** and four points in `legal.png`.

## Gotchas

A new ranking run changes the top six. Check the IDs in the event files and element trees before you change the expected answer.
