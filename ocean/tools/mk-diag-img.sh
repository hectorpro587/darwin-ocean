#!/bin/sh
# Build the RAM-only ocean diagnostic boot image.
#
#   ocean/tools/mk-diag-img.sh [KERNEL_DIR] [OUT.img]
#
# KERNEL_DIR defaults to refs/android_kernel_motorola_sdm632.
# The image prints the loader banner and halts on a dummy payload; it does not
# start XNU and writes nothing to storage.
set -eu

ROOT=$(cd "$(dirname "$0")/../.." && pwd)
K=${1:-"$ROOT/refs/android_kernel_motorola_sdm632"}
OUT=${2:-/tmp/ocean-diag.img}

TMP=$(mktemp -d)
trap 'rm -rf "$TMP"' EXIT

"$ROOT/ocean/tools/mk-ocean-dtb.sh" "$K" "$TMP/ocean.dtb"
(
	cd "$ROOT/ocean/shim"
	bash build.sh out
)

printf 'SWEETXNU' > "$TMP/ramdisk"
truncate -s 680 "$TMP/ramdisk"

cargo run --quiet --manifest-path "$ROOT/tools/oceantool/Cargo.toml" -- boot-image \
	--loader "$ROOT/ocean/shim/out/loader.Image" \
	--dtb "$TMP/ocean.dtb" \
	--ramdisk "$TMP/ramdisk" \
	--out "$OUT"

echo "wrote $OUT"
echo "boot with: fastboot boot $OUT"
