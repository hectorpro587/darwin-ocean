#!/bin/sh
# Build an ocean XNU boot image from a kernel artifact and the local ocean DTB.
#
#   OCEAN_DTB=/tmp/ocean-pvt1.dtb ocean/tools/mk-xnu-img.sh KERNEL OUT.img ["boot-args"]
#
# KERNEL is the xnu-kernel artifact (kernel.development.sweet). The DTB is
# vendor-derived and must stay local. No Apple or vendor file is committed.
set -eu

K=${1:?usage: OCEAN_DTB=... mk-xnu-img.sh KERNEL OUT.img [boot-args]}
OUT=${2:?usage: OCEAN_DTB=... mk-xnu-img.sh KERNEL OUT.img [boot-args]}
CMD=${3:-"debug=0xc serial=3 cpus=1 keepsyms=1 wdt=-1"}

ROOT=$(cd "$(dirname "$0")/../.." && pwd)
DTB=${OCEAN_DTB:?set OCEAN_DTB to the local ocean DTB (ocean/tools/mk-ocean-dtb.sh)}

TMP=$(mktemp -d)
trap 'rm -rf "$TMP"' EXIT

"$ROOT/ocean/tools/mkadt_ocean.py" "$TMP/ocean.adt"
python3 "$ROOT/tools/mkpayload.py" "$K" "$TMP/ocean.adt" "$TMP/payload.bin" --cmdline "$CMD"

cargo run --quiet --manifest-path "$ROOT/tools/oceantool/Cargo.toml" -- boot-image \
	--loader "$ROOT/ocean/shim/out/loader.Image" \
	--dtb "$DTB" \
	--ramdisk "$TMP/payload.bin" \
	--out "$OUT"

echo "boot-args: $CMD"
