# Check a roster

An organizer can change one selected form to satisfy a team rule.

## Sub-features

- `illegal` checks the missing Psychic type.
- `legal` checks the corrected selection and the same cost.

## How to get to it (user POV)

Open **Fix an illegal roster** on the home page or in **Tutorials**. In Studio, select **Willpower Cup** under **Examples**. Select **Rule tools**, then **Advanced**.

## Driving it with Rune

Preconditions: Keep the initial Willpower rankings for **Use top six from last run**.

- Run `npm test`. Select **Load example**, **Apply rules**, **Roster**, **Use top six from last run**, and **Check roster**. Expect **Illegal roster** and six points in `roster.png`.
- Check the message below the total. It must identify the missing Psychic type and name Murkrow (Shadow), Murkrow, and Annihilape. Compare the full message with the tutorial.
- Change **Selected three (optional)** to `murkrow_shadow,murkrow,metang`. Check again. Expect **Legal roster** and six points in `legal.png`.

## Gotchas

A new ranking run changes the top six. Check the IDs in the event files and element trees before you change the expected answer.
