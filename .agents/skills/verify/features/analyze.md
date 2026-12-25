# Read the balance of an official cup

A designer can analyze an official cup and use the raw battle ratings.

## Sub-features

- `community` opens an official cup from the start window.
- `cup-matrix` checks the win count of each form against the raw matrix.
- `cup-shields` checks the balance at 0, 1 and 2 shields.
- `shields` checks the same measures in **Balance**.

## How to get to it (user POV)

Select a cup under **Community** and wait for **Complete**. Open **Balance**, then **Compare 0, 1 and 2 shields**. In a terminal, run `pvprank-studio community gymbreakers` and send the result to `pvprank-studio analyze --matrix -`.

## Driving it with Rune and the CLI

Preconditions: The doctor check passes.

- Run `npm test -- creation search-options rankings`. `community.png` must show **Complete** and **Local draft**. `shields.png` must show the measures of the CLI command `shields`.
- Run `.agents/skills/verify/scripts/cli-proof.mjs`. It counts the wins of each Gymbreakers form again from `cli/cup-matrix.out`. A form wins if its rating is higher than the rating of its opponent.
- After a change that must keep the results, use `--against` with a CLI of the base commit. The matrix, the counts and the measures must have equal bytes.

## Gotchas

A mirror is not a battle, so do not count the diagonal of the matrix.
At the time limit, the ratings can be 500 and 499. That battle has a winner. Do not use 500 as the limit for a win.
