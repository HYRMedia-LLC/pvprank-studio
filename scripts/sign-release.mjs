// Run on the release machine after collecting the tested desktop and CLI packages.
import { createPrivateKey, createPublicKey, generateKeyPairSync, sign, verify } from "node:crypto"
import { existsSync, mkdirSync, readFileSync, writeFileSync } from "node:fs"
import { homedir } from "node:os"
import { dirname, join, resolve } from "node:path"
import { fileURLToPath } from "node:url"
import assert from "node:assert/strict"
import { checkPlatform, manifestText, platforms } from "./release/packages.mjs"

const root = fileURLToPath(new URL("../", import.meta.url))
const version = JSON.parse(readFileSync(join(root, "package.json"), "utf8")).version
const pin = join(root, "crates/desktop/update-key.hex")
const key = resolve(process.env.STUDIO_UPDATE_KEY || join(homedir(), ".config/pvprank-studio/updates-ed25519.pem"))
const publicHex = publicKey => Buffer.from(publicKey.export({ format: "jwk" }).x, "base64url").toString("hex")
assert(!key.startsWith(root), "Keep the release key outside the checkout.")
if (process.argv[2] === "--init") {
  assert(!existsSync(pin), "This app already has a trusted public key.")
  const { privateKey, publicKey } = generateKeyPairSync("ed25519")
  mkdirSync(dirname(key), { recursive: true, mode: 0o700 })
  writeFileSync(key, privateKey.export({ type: "pkcs8", format: "pem" }), { flag: "wx", mode: 0o600 })
  writeFileSync(pin, publicHex(publicKey) + "\n", { flag: "wx" })
  console.log("Created the local signing key and the public key for Studio.")
} else {
  const dir = resolve(process.argv[2] || join(root, "dist", "v" + version))
  const privateKey = createPrivateKey(readFileSync(key))
  const publicKey = createPublicKey(privateKey)
  assert.equal(publicHex(publicKey), readFileSync(pin, "utf8").trim(), "The release key does not match Studio.")
  const hashes = Object.assign({}, ...Object.keys(platforms).map(platform => checkPlatform(dir, version, platform)))
  const manifest = Buffer.from(manifestText(hashes))
  const signature = sign(null, manifest, privateKey)
  assert(verify(null, manifest, publicKey, signature))
  writeFileSync(join(dir, "SHA256SUMS"), manifest)
  writeFileSync(join(dir, "SHA256SUMS.sig"), signature)
  console.log("Signed and verified", Object.keys(hashes).length, "packages for v" + version)
}
