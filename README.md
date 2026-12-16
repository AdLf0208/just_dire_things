# Just Dire Things for Horizon

A clean-room Rust rewrite of **Just Dire Things 1.5.7** for
Horizon (Minecraft Java 26.3): the Simple Coal Generator
(`justdirethings:generatort1`) and the four coals it burns (`coal_t1..t4`), the
redstone control, the coal blocks, the ferricore chain, the ferricore tools and
armour. Ported from MIT source; see
[`LICENSE-NOTICE.md`](LICENSE-NOTICE.md). Local-only until the maintainer
approves publishing.

## What the slice implements

- the generator block + item, carried from the jar (models, textures, lang,
  loot, recipe, pickaxe tag);
- a 1,000,000 FE **insert-only** buffer (`Capabilities.Energy.BLOCK`, API 142),
  exactly upstream's `EnergyStorageNoReceive`;
- a one-slot fuel container (automation + harness path);
- a server tick that burns any `minecraft:cooking_fuel` item at 15 FE per burn
  tick, with the fuel's own `speed_multiplier` (vanilla coal: 60 FE/t for 400
  ticks = 24,000 FE; Primal Coal: 120 FE/t for 600 ticks = 72,000 FE), pausing
  when the buffer is full and continuing seamlessly across fuel boundaries;
- `/justdirethings info <x> <y> <z>` and `/justdirethings set <fe> <x> <y> <z>`
  (the latter a harness control).
- slice 3 (0.2.4): the four coal blocks (`coalblock_t1..t4`) and the charcoal
  block as placeable blocks and generator fuels (720,000 FE at multiplier 2 up
  to 19,440,000 FE at multiplier 16; charcoal block 240,000 FE at multiplier 1),
  with their compression/unpack recipes.
- slice 5 (0.2.6): the six ferricore base tools (pickaxe, axe, shovel, hoe,
  sword, bow) on vanilla tool templates with the FERRICORE tier's components.
- slice 6 (0.2.7): the four ferricore armour pieces (helmet, chestplate,
  leggings, boots) on vanilla armour templates with the FERRICORE tier's armour
  points (2/6/5/2), durability (165/240/225/195), enchantability 9 and the
  ferricore-ingot repair, with their shaped recipes, tags and worn layer.

## Not in this slice

Push-out to neighbours, the GUI/menu, the Fuel Generator, the Energy
Transmitter, the pocket generator, item automation, goo, time crystals and tools
are recorded gaps in [`notes.md`](notes.md).

## Build

This is a flat **SDK package** (Horizon's mod-API merge retired `.hnmod`): one
`.hmod` carries the code (`src/lib.rs` + `src/runtime.rs`) and the content
(`assets/`, `data/`), built by the launcher against the game build
`horizon-mod.toml`'s `[native]` pins.

```sh
# the pure logic, without the game
cargo test

# everything else runs hosted (Tier G primary) on the author repo's
# test/github-actions-justdirethings branch:
bash ports/tools/gh-slice.sh prepare justdirethings   # exact slice bytes + workflow
bash ports/tools/gh-slice.sh dispatch justdirethings  # RUN_ID
bash ports/tools/gh-slice.sh watch-bg justdirethings <run-id> && \
    bash ports/tools/gh-slice.sh await justdirethings <run-id>
bash ports/tools/gh-slice.sh mirror justdirethings <run-id>

# the delivered package (local packaging step, no game build):
tools/package.sh                          # build, check, deliver + hash
```

The fetched SDK (`.horizon/sdk/`, from any `cargo horizon-mod` command) is never
packed. Content sources are rebuilt from the jar with
`python3 tools/assemble_content.py`.

The deliverable is **`justdirethings.hmod` in this directory** (the package is
the port: there is no separate content file and no `.hnmod`):
`justdirethings 0.2.7 (native-mod, format native-1/7ec3f5b…/e59da90…, for 26.3)`.
Its size, SHA-256, entry count and the reproducibility check are recorded in
[`VALIDATION.md`](VALIDATION.md) and [`RECEIPT.md`](RECEIPT.md) — this file
travels inside the package, so it cannot quote the package's own hash and stay
true.

`tools/e2e.sh` is the in-game scenario, run on the game the launcher built from
this package at the campaign pin:

```sh
ports/tools/launcher-game.sh build justdirethings
eval "$(ports/tools/launcher-game.sh env justdirethings)"
ports/tools/build-slot.sh run --job jdt-e2e --port ports/justdirethings \
    --step e2e -- bash ports/justdirethings/tools/e2e.sh
```

It covers the generator (coal at 24,000 FE, Primal Coal at 72,000, the full-buffer
gate, the capacity clamp), the four redstone modes, and a distance differential on
the harness commands; `CONTROL_GAME` (exported by `launcher-game.sh env`) makes one
leg run on the same Nightly without the package, and `SELFTEST=1` /
`SELFTEST=redstone` flip one assertion each.
