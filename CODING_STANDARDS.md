# Coding standards

Use these rules to write and to review a change. [AGENTS.md](AGENTS.md) gives the procedure and the rules for the public build.

1. When a message explains why a result misleads, correct the result and remove the message.
2. Put scoring, legality, and battle calculations in the Rust crate that [owns them](ARCHITECTURE.md#component-owners).
   The desktop app and the CLI call the same operation. A view only shows its result.
3. Prove a displayed number against the CLI in the [desktop replay](scripts/smoke.mjs). Do not copy an expected ranking into the test
   when the CLI can calculate it.
4. In a replay scene, wait for a key that shows the result of the input. Do not add a fixed delay.
5. A scene group makes its own state. It does not use the result of another group. Each scene name is unique.
6. Do not weaken an assertion or increase a time limit to get a pass. Find the cause.
7. Write a comment only for a reason that the code cannot show.
