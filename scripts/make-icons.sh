#!/usr/bin/env bash
# Makes the Windows and Linux icons from crates/desktop/assets/AppIcon.png. Run it on a Mac
# after the icon changes, and commit the results. The macOS bundle compiles AppIcon.icon instead.
set -euo pipefail
cd "$(dirname "$0")/../crates/desktop/assets"
work="$(mktemp -d "${TMPDIR:-/tmp}/studio-icons.XXXXXXXX")"
trap 'rm -rf "$work"' EXIT
sizes=(16 24 32 48 64 256)
for size in "${sizes[@]}"; do
  sips -z "$size" "$size" AppIcon.png --out "$work/$size.png" >/dev/null
done
cp "$work/256.png" AppIcon-256.png
# An ICO file is a directory of PNG images: a 6-byte header, a 16-byte entry for each image,
# then the images.
node - "$work" "${sizes[@]}" <<'EOF'
const fs = require("node:fs")
const [dir, ...sizes] = process.argv.slice(2)
const pngs = sizes.map(s => fs.readFileSync(`${dir}/${s}.png`))
const head = Buffer.alloc(6 + 16 * pngs.length)
head.writeUInt16LE(1, 2)
head.writeUInt16LE(pngs.length, 4)
let offset = head.length
pngs.forEach((png, i) => {
  const e = 6 + 16 * i
  const size = Number(sizes[i])
  head[e] = head[e + 1] = size >= 256 ? 0 : size
  head.writeUInt16LE(1, e + 4)
  head.writeUInt16LE(32, e + 6)
  head.writeUInt32LE(png.length, e + 8)
  head.writeUInt32LE(offset, e + 12)
  offset += png.length
})
fs.writeFileSync("AppIcon.ico", Buffer.concat([head, ...pngs]))
EOF
printf 'Wrote AppIcon.ico and AppIcon-256.png\n'
