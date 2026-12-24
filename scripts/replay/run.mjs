// Runs one scene group for smoke.mjs, and reports the names of its scenes.
import { groups } from "./groups.mjs"
import { captures } from "./harness.mjs"

const [name = ""] = process.argv.slice(2)
groups[name]()
process.send?.(captures)
