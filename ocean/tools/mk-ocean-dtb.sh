#!/bin/sh
# Build a local ocean DTB from the LineageOS kernel sources.
#
#   ocean/tools/mk-ocean-dtb.sh KERNEL_DIR OUT.dtb
#
# KERNEL_DIR is a Motorola SDM632 kernel checkout (the LineageOS tree).
# The output is a vendor-derived device tree: keep it out of git.
# Defaults: XT1955-2 / PVT1 / row, board-id 0x43 0xC100.
set -eu

K=${1:?usage: mk-ocean-dtb.sh KERNEL_DIR OUT.dtb}
OUT=${2:?usage: mk-ocean-dtb.sh KERNEL_DIR OUT.dtb}

TMP=$(mktemp -d)
trap 'rm -rf "$TMP"' EXIT
cd "$K"

CPP="cpp -nostdinc -undef -x assembler-with-cpp -I arch/arm64/boot/dts/qcom -I include -I arch/arm64/include"

$CPP arch/arm64/boot/dts/qcom/sdm632-ocean-base.dts -o "$TMP/base.dts"
$CPP arch/arm64/boot/dts/qcom/sdm632-ocean-row-pvt1-overlay.dts -o "$TMP/overlay.dts"

dtc -@ -I dts -O dtb -o "$TMP/base.dtb" "$TMP/base.dts" 2>/dev/null
dtc -@ -I dts -O dtb -o "$TMP/overlay.dtbo" "$TMP/overlay.dts" 2>/dev/null
fdtoverlay -i "$TMP/base.dtb" -o "$TMP/merged.dtb" "$TMP/overlay.dtbo"

# The overlay's root properties (model, board-id) are outside a fragment and
# fdtoverlay does not apply them. Set the PVT1 row values explicitly.
cp "$TMP/merged.dtb" "$OUT"
fdtput -t x "$OUT" / qcom,board-id 0x43 0xC100
fdtput -t s "$OUT" / model ocean
fdtput -t s "$OUT" / qcom,msm-name SDM632

echo "wrote $OUT"
echo "  board-id: $(fdtget -t x "$OUT" / qcom,board-id)"
echo "  msm-id:   $(fdtget -t x "$OUT" / qcom,msm-id)"
echo "  model:    $(fdtget -t s "$OUT" / model)"
