// The files of a Studio release, their names, and the signed checksum list.
import assert from "node:assert/strict"
import { createHash, createPublicKey, verify } from "node:crypto"
import { readFileSync } from "node:fs"
import { join } from "node:path"

/** The two packages of each platform: the desktop app and the CLI. Released apps use these exact names. */
export const platforms = {
  "linux-arm64": ["-cli.tar.gz", ".AppImage"],
  "linux-x64": ["-cli.tar.gz", ".AppImage"],
  "macos-arm64": ["-cli.zip", ".zip"],
  "windows-x64": ["-cli.zip", ".msi"]
}
/** GitHub Actions builds these platforms. A Mac with the signing identity builds the other one. */
export const ciPlatforms = ["linux-arm64", "linux-x64", "windows-x64"]
export const macPlatform = "macos-arm64"

const prefix = (version, platform) => `PvPRank-Studio-v${version}-${platform}`
export const packagesOf = (version, platform) => platforms[platform].map(end => prefix(version, platform) + end)
export const checksumFile = (version, platform) => prefix(version, platform) + ".sha256"
export const packageNames = version => Object.keys(platforms).flatMap(platform => packagesOf(version, platform))
export const releaseFiles = version => [...packageNames(version), "SHA256SUMS", "SHA256SUMS.sig"]
export const sha256 = bytes => createHash("sha256").update(bytes).digest("hex")

/** The checksums of the packages of one platform. Fails if a package is absent or different from its checksum file. */
export function checkPlatform(dir, version, platform) {
  const lines = readFileSync(join(dir, checksumFile(version, platform)), "utf8").trim().split(/\r?\n/)
  return Object.fromEntries(packagesOf(version, platform).map(name => {
    const hash = sha256(readFileSync(join(dir, name)))
    assert(lines.includes(hash + "  " + name) || lines.includes(hash + " *" + name), "The checksum is different for " + name)
    return [name, hash]
  }))
}

export const manifestText = hashes => Object.entries(hashes).map(([name, hash]) => hash + "  " + name + "\n").join("")

/** Reads a signed checksum list. Fails if the signature is not from the key of Studio, or if the list has other packages. */
export function readManifest({ manifest, signature, publicHex, version }) {
  const x = Buffer.from(publicHex.trim(), "hex").toString("base64url")
  const key = createPublicKey({ key: { kty: "OKP", crv: "Ed25519", x }, format: "jwk" })
  assert(verify(null, manifest, key, signature), "The signature of SHA256SUMS is not from the release key of Studio.")
  const hashes = Object.fromEntries(manifest.toString("utf8").trimEnd().split("\n").map(line => {
    const [hash = "", name = ""] = line.split("  ")
    assert.match(hash, /^[0-9a-f]{64}$/, "SHA256SUMS has a line without a checksum.")
    return [name, hash]
  }))
  assert.deepEqual(Object.keys(hashes).sort(), packageNames(version).sort(), "SHA256SUMS does not list the eight packages of " + version)
  assert.equal(manifest.toString("utf8"), manifestText(hashes), "SHA256SUMS has a repeated or changed line.")
  return hashes
}
