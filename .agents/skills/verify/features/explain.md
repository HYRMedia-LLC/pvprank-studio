# Explain why a form cannot enter

A designer can ask why a form is in the cup or not.

## Sub-features

- `explanation` checks a ban that also covers a Shadow form.
- `explanation-type` checks a form with none of the allowed types.
- `explanation-cp` checks a form that is unavailable at the CP limit.
- `explanation-eligible` checks a permitted form.

## How to get to it (user POV)

Open a cup. Select **Rule tools**, type a name under **Pokémon**, and select **Explain**. In a terminal, run `pvprank-studio explain <draft> <name>`.

## Driving it with Rune and the CLI

Preconditions: Use Willpower Cup.

- Run `npm test -- tools`. The replay asks for Shadow Gardevoir, Tinkaton, Mewtwo and Annihilape. Each image must show the state and the reasons of the CLI.
- `explanation.png` must show **Excluded** and `The ban on Gardevoir covers this form.`
- `explanation-type.png` must show `This form has none of the allowed types (dark, psychic, fighting).`
- `explanation-cp.png` must show `This form is unavailable at 1500 CP.`
- Run `.agents/skills/verify/scripts/cli-proof.mjs`. The cases `explain-*` check the full list of reasons, also for a Mega form.

## Gotchas

Mewtwo has an allowed type, so its only reason is the CP limit. A form with more than one problem can show one reason: the reasons of the game data come before the rules of the cup.
