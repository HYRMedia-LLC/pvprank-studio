// Tests that a scene group cannot use the profile of the user or the working folder as its home.
import assert from "node:assert/strict"
import { spawnSync } from "node:child_process"
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs"
import { tmpdir } from "node:os"
import { join } from "node:path"
import { test } from "node:test"
import { fileURLToPath } from "node:url"

test("a scene group does not start without its own home folder", t => {
  const cwd = mkdtempSync(join(tmpdir(), "studio-replay-"))
  t.after(() => rmSync(cwd, { recursive: true }))
  const work = join(cwd, "unsaved.json")
  writeFileSync(work, "unsaved work")
  // The folder has no Studio programs, so a group that starts cannot open a library.
  for (const home of [undefined, ""]) {
    const { status, stderr } = spawnSync(process.execPath, [fileURLToPath(new URL("run.mjs", import.meta.url)), "appearance"],
      { cwd, env: { ...process.env, CARGO_TARGET_DIR: cwd, STUDIO_REPLAY_HOME: home }, encoding: "utf8" })
    assert.equal(readFileSync(work, "utf8"), "unsaved work")
    assert.notEqual(status, 0)
    assert.match(stderr, /STUDIO_REPLAY_HOME/)
  }
})
