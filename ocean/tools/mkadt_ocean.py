#!/usr/bin/env python3
"""Apple Device Tree for the Motorola moto g(7) power (ocean, SDM632/MSM8953).

Same contract as the vince ADT: GICv2, the LK splash buffer as a 24 bpp
framebuffer console, and no topaz hardware nodes whose drivers would poke
addresses that do not exist here. Display, GIC and memory values come from the
live phone and the downstream ocean device tree.

  mkadt_ocean.py OUT.adt [--dump]
"""
import os, struct, sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(HERE, '..', '..', 'tools'))
import adt  # noqa: E402
from mkadt import node, u32, u64, cstr, d22ap_product, BOOT_MANIFEST_HASH  # noqa: E402

# Kernel-managed RAM. Keep the vince range for the first bring-up: it is
# cacheable RAM and below 0x80000000, where start.s maps the early framebuffer
# in L1 slot 2. LK loads the loader at 0x80008000 and the ramdisk below this
# range. Verify against the ocean memory map before trusting it for more RAM.
PHYS_BASE = 0x20000000
MEM_SIZE = 0x60000000  # 1.5 GiB: 0x20000000 - 0x7fffffff
# /arm-io children are relative to this; it must not be 0 (serial_init bails)
SOC_BASE = 0x01000000
# GICv2 (qcom,msm-qgic2): distributor and CPU interface, one 4 KiB page each.
GICD, GICD_SIZE = 0x0b000000, 0x1000
GICC, GICC_SIZE = 0x0b002000, 0x1000
TIMEBASE = 19200000
VTIMER_INTID = 20  # Qualcomm PPI numbering on this SoC
# LK splash buffer: 720x1520, packed 24 bpp (bytes B,G,R), stride 2160.
FB, FB_SIZE = 0x90001000, 720 * 1520 * 3
FB_W, FB_H, FB_STRIDE = 720, 1520, 2160
SWEET_ECID = 0x4f4345414e000001  # 'OCEAN' + 1, synthetic


def build(seed=None):
    seed = seed if seed is not None else os.urandom(64)
    phandle = iter(range(1, 1000))
    ph = lambda: ('AAPL,phandle', u32(next(phandle)))

    chosen = node('chosen', [
        ph(),
        ('dram-base', u64(PHYS_BASE)),
        ('dram-size', u64(MEM_SIZE)),
        ('random-seed', seed),
        ('debug-enabled', u32(1)),
        ('firmware-version', cstr('ocean-loader')),
        ('system-firmware-version', cstr('ocean-loader')),
        ('boot-manifest-hash', BOOT_MANIFEST_HASH),
        ('crypto-hash-method', cstr('sha2-384')),
        ('display-scale', u32(3)),
        ('unique-chip-id', struct.pack('<Q', SWEET_ECID)),
        ('chip-id', u32(0x8015)),
        ('certificate-production-status', u32(0)),
        ('effective-production-status-ap', u32(0)),
        ('certificate-security-mode', u32(1)),
        ('effective-security-mode-sep', u32(1)),
    ], [node('memory-map', [ph()]),
        node('asmb', [ph(), ('lp-sip0', u64(0x6f)), ('lp-sip1', u32(1))])])

    # SDM632: 4x Cortex-A73 + 4x Cortex-A53. Only cpu0 is "running"; the
    # boot-arg cpus=N selects how many are used (N=1 for the first boots).
    # The first bring-up keeps vince's homogeneous cluster description and
    # CPU personality strings: they are what this kernel already knows. The
    # real two-cluster topology is a later fix, after a log shows what the
    # scheduler and the clock driver read.
    cpu_nodes = []
    for core in range(8):
        mpidr = (0x100 if core >= 4 else 0) | (core & 3)
        cpu_nodes.append(node(f'cpu{core}', [
            ph(),
            ('device_type', cstr('cpu')),
            ('compatible', cstr('qcom,kryo260') + cstr('qcom,kryo470') + cstr('ARM,v8')),
            ('reg', u32(mpidr)),
            ('cpu-id', u32(core)),
            ('cluster-id', u32(0)),
            ('cluster-type', u32(0)),
            ('die-cluster-id', u32(0)),
            ('cluster-core-id', u32(core)),
            ('l2-cache-id', u32(core >> 2)),
            ('l2-cache-size', u32(0x80000)),
            ('l3-cache-id', u32(0)),
            ('state', cstr('running' if core == 0 else 'stopped')),
            ('timebase-frequency', u32(TIMEBASE)),
            ('clock-frequency', u32(1800000000)),
            ('bus-frequency', u32(100000000)),
            ('memory-frequency', u32(933000000)),
            ('peripheral-frequency', u32(TIMEBASE)),
            ('fixed-frequency', u32(TIMEBASE)),
        ]))
    cpus = node('cpus', [ph(), ('#address-cells', u32(1)), ('#size-cells', u32(0))], cpu_nodes)

    gic = node('gic', [
        ph(),
        ('compatible', cstr('arm,gic-v2') + cstr('qcom,msm-qgic2')),
        ('interrupt-controller', b''),
        ('virtual-timer-intid', u32(VTIMER_INTID)),
        ('reg', u64(GICD - SOC_BASE, GICD_SIZE, GICC - SOC_BASE, GICC_SIZE)),
    ])
    arm_io = node('arm-io', [
        ph(),
        ('device_type', cstr('sweet-io')),
        ('compatible', cstr('sweet-io') + cstr('arm-io')),
        ('#address-cells', u32(2)),
        ('#size-cells', u32(2)),
        ('ranges', u64(0, SOC_BASE, 0x100000000 - SOC_BASE)),
    ], [gic,
        node('wdt', [ph(), ('no-pmu', u32(1))]),
        # IOMobileFramebuffer counts /arm-io children with this device_type and
        # reads the canvas size; AppleCLCD matches compatible "sweet,display".
        node('disp0', [
            ph(),
            ('device_type', cstr('display-subsystem')),
            ('compatible', cstr('sweet,display')),
            ('canvas-width', u32(1125)),
            ('canvas-height', u32(2436)),
        ])])

    fbcon = node('sweet-fbcon', [
        ph(),
        ('reg', u64(FB, FB_SIZE)),
        ('width', u32(FB_W)),
        ('height', u32(FB_H)),
        ('stride', u32(FB_STRIDE)),
    ])

    defaults = node('defaults', [ph(), ('no-effaceable-storage', u32(1))])
    buttons = node('buttons', [
        ph(),
        ('button-names', cstr('volup') + cstr('voldown') + cstr('hold')),
        ('home-button-type', u32(2)),
        ('opposed-power-vol-buttons', u32(1)),
    ])

    product_props = d22ap_product()
    if product_props:
        product_props = [(k, cstr('sRGB') if k == 'artwork-display-gamut' else v) for k, v in product_props]
    product = [node('product', [ph()] + product_props)] if product_props else []

    return node('device-tree', [
        ph(),
        # xiaomi,sweet is still the platform-expert match in the base kernel
        # (xnu/patches/0016); keep it until the match is renamed to ocean.
        ('compatible', cstr('D22AP') + cstr('iPhone10,3') + cstr('motorola,ocean') +
         cstr('xiaomi,sweet') + cstr('qcom,sdm632') + cstr('qcom,msm8953') + cstr('AppleARM')),
        ('model', cstr('iPhone10,3')),
        ('target-type', cstr('D22')),
        ('target-sub-type', cstr('D22AP')),
        ('manufacturer', cstr('Apple Inc.')),
        ('#address-cells', u32(2)),
        ('#size-cells', u32(2)),
    ], [chosen, defaults, cpus, arm_io, fbcon, buttons] + product)


if __name__ == '__main__':
    root = build()
    blob = adt.serialize(root)
    open(sys.argv[1], 'wb').write(blob)
    if '--dump' in sys.argv:
        adt.dump(adt.parse(blob)[0])
    print(f'{sys.argv[1]}: {len(blob)} bytes', file=sys.stderr)
