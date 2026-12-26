// Runs one scene group for smoke.mjs, and reports the names of its scenes.
import assert from "node:assert/strict"
import { groups } from "./groups.mjs"
import { captures, home } from "./harness.mjs"

const [name = ""] = process.argv.slice(2)
// Studio uses the profile of the user when its home is empty.
assert(home, `Set STUDIO_REPLAY_HOME to an empty folder, or use "npm test -- ${name}", which makes one.`)
groups[name]()
process.send?.(captures)
