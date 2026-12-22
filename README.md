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
- slice 7 (0.2.8): the ferricore block, the ingot chain's compression block -
  the jar's blockstate/model/texture, its block declaration (strength 5.0/6.0,
  metal sound, correct tool required), loot table, both 9x9 recipes (9 ingots
  -> block, block -> 9 ingots) and the `c:storage_blocks/ferricore` tags.
- slice 8 (0.2.9): the Simple Fuel Generator (`generatorfluidt1`), the
  fluid-burning sibling - a 4,000 mB tank (`Capabilities.Fluid.BLOCK`), a
  5,000,000 FE insert-only buffer, a tick that burns 1 mB of a refined fuel
  fluid per tick at its FE per mB (Blaze Ember 450, Voidflame 1,300, Eclipse
  Ember 4,000), and a bucket click that fills or drains the tank.
- slice 9 (0.2.10): Blaze Ember (`refined_t2_fluid`) as a world fluid with its
  bucket, and the fuel slot's container drain (`handleItemStack`) - a bucket in
  the slot empties into the tank and leaves an empty bucket, and the tank burns
  it at 450 FE per mB.
- slice 10 (0.2.11): Voidflame (`refined_t3_fluid`) and Eclipse Ember
  (`refined_t4_fluid`) as world fluids with their buckets - the rest of the
  fuel-fluids row; each bucket drains into the Fuel Generator's tank (1,000 mB,
  an empty bucket left) and burns at its own FE per mB (1,300 / 4,000).
- slice 11 (0.2.12): the Energy Transmitter (`energytransmitter`) - a
  1,000,000 FE buffer any face can fill or drain, six saved face modes
  (`both`/`pull`/`push`/`off`), and a redstone-gated tick that pulls FE from
  neighbours that offer it and pushes it into neighbours that take it (at most
  1,000 FE per tick each way); `/justdirethings side` stands in for its GUI.
- slice 12 (0.2.13): the generators' push-out (`providePowerAdjacent`) - the
  Simple Coal Generator offers each adjacent FE handler 10,000 FE a tick
  (`fePerTick x 10`) and the Simple Fuel Generator 50,000, draining their own
  buffers in face order (down, up, north, south, west, east) into whatever
  neighbour takes it - the Energy Transmitter is the sink.
- slice 13 (0.2.14): break behaviour - a broken machine's item carries its
  block entity's saved data as vanilla `minecraft:block_entity_data`
  (buffer, burn, tank, redstone mode, transmitter faces and the fuel slot's
  contents), which placement applies; the fuel slot's stacks no longer scatter
  on removal, and a placed item is clamped to its machine's capacity.
- slice 14 (0.2.15): the Simple Coal Generator's **menu** - the first menu this
  port ships: right-clicking the block opens its one fuel slot and the four
  data slots upstream's `GeneratorT1BE` syncs (energy low/high, burn remaining,
  max burn), with a screen that draws the FE and burn readouts and the raw data
  values; the fuel slot refuses what cannot burn, as upstream's `FuelSlot` does.
- slice 15 (0.2.16): the Simple Fuel Generator's **menu** - right-clicking the
  block opens its one fuel slot and the five data slots upstream syncs
  (`PoweredMachineContainerData`: energy low/high; `FluidContainerData`: fluid
  id, amount low/high), with a screen that draws the FE, tank and raw data
  values; the fuel slot takes only this mod's refined fuel buckets, as
  upstream's `RefinedFuelSlot` takes fuel containers, so a shift-clicked
  Blaze Ember bucket drains into the tank and leaves the empty bucket.
- slice 16 (0.2.17): the Energy Transmitter's **menu** - right-clicking the
  block opens upstream's one machine slot and the port's seven data slots: the
  six faces in `Direction::ALL` order and the redstone mode, which
  `/justdirethings side` / `mode` edit while the menu shows them, with a screen
  that draws each face, the mode and the raw data values.
- slice 17 (0.2.18): the Energy Transmitter's **area scan** (`AreaAffectingBE`)
  - a saved radius (0-5, default 0) scans the box around the block
  nearest-first; `/justdirethings area` sets the radius and the info line shows
  it. The lossy charge (`calculateLoss`, 1 % per block of Manhattan distance)
  stays pinned by unit tests: since slice 20 no FE receiver in this port is
  area-charged (a scanned transmitter is balanced instead).
- slice 18 (0.2.19): the Energy Transmitter's **filter** (`FilterableBE` +
  `isStackValidFilter`) - its nine filter slots decide which scanned
  transmitters the network balance includes by their block item: a listed item
  passes only with the allowlist on, an unlisted one only with it off (the
  default blocklist), `/justdirethings filter` sets the two saved flags, and
  the filter slots are put-only and hold one item.
- slice 19 (0.2.20): the Energy Transmitter's **machine slot drains a battery
  item** (`drainFromSlot` + `transmitPower(itemStorage, networkStorage,
  fePerTick)`) - the carried Pocket Generator (`justdirethings:pocket_generator`,
  a 1,000,000 FE item buffer in its `forge_energy` component) gives up to 1,000
  FE a tick into the transmitter's buffer while the redstone gate is active and
  the buffer has room; the info line shows the slot's item and its stored FE,
  and `/justdirethings energy` sets it (a harness control).
- slice 20 (0.2.21): the Energy Transmitter's **network balance**
  (`balanceEnergy`) - every transmitter the area scan finds (itself first, then
  nearest first) is set to the network's average, the remainder to the first
  members, and an already-balanced network is left alone; a scanned
  transmitter is balanced and never area-charged (upstream's
  `getBlocksToCharge` split), and each member's buffer is read and written
  through its block entity's saved data.
- slice 21 (0.2.22): the **Pocket Generator's own generation**
  (`PocketGenerator.tryBurn`, gap 5) - its one-slot item container is its fuel
  slot, a fuel tick pays 15 x (4 x fuel multiplier) FE into its own buffer while
  there is room (coal: 400 ticks at 60 FE/t = 24,000 FE), its menu opens on a
  right-click (a one-row chest menu: the pin has no item-menu screen type), and
  the Energy Transmitter burns the slot's pocket generator before it drains it
  (`drainFromSlot`'s order).
- slice 23 (0.2.23): the **Pocket Generator's crafting recipe** - the jar's
  `iri`/`cfc`/`iri` grid (ferricore ingot, redstone block, coal, furnace)
  crafts it in a vanilla crafting table, and the crafted item's menu takes one
  coal into its fuel slot.
- slice 25 (0.2.24): the **Item Collector** (`itemcollector`), the first block
  of the item-automation family - a machine block with one item slot
  (reachable from every face) and a server tick that claims the dropped items
  around it: a whole stack goes in and its entity is discarded, a stack larger
  than the room leaves its remainder in the world, and another item is refused
  while the slot is full. The area is a saved radius (default 1 block each
  side; the jar's default area is radius 0 at the block it faces, which this
  pin cannot read - no `facing` block property).
- slice 26 (0.2.25): the **Simple Sensor** (`sensort1`) - a filter slot and a
  server tick that counts what its box holds per target (block, air, hostile,
  passive, adult, child, player, living, item), compares the count the jar's
  way (greater than, less than, equals) and powers its neighbours with a 15
  redstone signal (weak and, when the strong flag is set, direct) while the
  comparison holds. Its block part answers `is_signal_source` and
  `block_signal` from the tick's mirrored signal, and the lamp beside it lights
  and goes dark with the match.
- slice 27 (0.2.26): the **Clicker** (`clickert1`) - one machine slot holding a
  tool and a server tick that, once per 20-tick cycle, lets a fake player use
  (or break) the block it faces, or use the item in the air; the pin's
  `ServerHost::fake_player` and `PlayerRef::perform_action_scoped` run the
  action as a player's packet would (reach and protection included) and the
  remaining tool goes back to the slot. The face is a saved setting (default
  north) because the content block API gives no `facing` property, and
  `/justdirethings clicker` sets the mode, target, sneak flag and face.
- slice 28 (0.2.27): the **Dropper** (`droppert1`) - one machine slot and a
  server tick that, once per 20-tick cycle, spawns the configured number of
  items (default one, up to a stack) from the slot into the cell it faces,
  with upstream's 0.3 motion and pick-up delay (`spawn_item_with_motion`); the
  remainder stays in the slot. The face is a saved setting (default down)
  because the content block API gives no `facing` property, and
  `/justdirethings dropper` sets the drop count, the pick-up delay and the
  face.

## Not in this slice

The rest of item automation (the sensor's T2, the clicker's T2, the
placer, breaker, swapper and fluid blocks), goo, time crystals and the deeper
machine settings are recorded gaps in [`notes.md`](notes.md).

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
bash ports/tools/gh-slice.sh mirror justdirethings <run-id>  # logs + the .hmod
```

The hosted workflow builds the package twice (byte-identical), runs
`check`/`fits` and the e2e; `mirror` deploys the `hmod-package-<runid>`
artifact to this directory. No local packaging step is needed.

The fetched SDK (`.horizon/sdk/`, from any `cargo horizon-mod` command) is never
packed. Content sources are rebuilt from the jar with
`python3 tools/assemble_content.py`.

The deliverable is **`justdirethings.hmod` in this directory** (the package is
the port: there is no separate content file and no `.hnmod`):
`justdirethings 0.2.24 (native-mod, format native-1/7ec3f5b…/e59da90…, for 26.3)`.
Its size, SHA-256, entry count and the reproducibility check are recorded in
[`VALIDATION.md`](VALIDATION.md) and [`RECEIPT.md`](RECEIPT.md) — this file
travels inside the package, so it cannot quote the package's own hash and stay
true.

`tools/e2e.sh` is the in-game scenario, run hosted (Tier G primary) on the game
the workflow builds from this package at the campaign pin:

```sh
bash ports/tools/gh-slice.sh prepare justdirethings   # test branch + workflow
bash ports/tools/gh-slice.sh dispatch justdirethings  # RUN_ID
bash ports/tools/gh-slice.sh watch-bg justdirethings <run-id> && \
    bash ports/tools/gh-slice.sh await justdirethings <run-id>
bash ports/tools/gh-slice.sh mirror justdirethings <run-id>
```

It covers the generator (coal at 24,000 FE, Primal Coal at 72,000, the full-buffer
gate, the capacity clamp), the four redstone modes, the generator's menu, and a
distance differential on the harness commands; the Item Collector claims the
dropped items around it into its slot; `CONTROL_GAME` (exported by
`launcher-game.sh env`) makes one leg run on the same Nightly without the package,
and `SELFTEST=1` / `SELFTEST=redstone` / `SELFTEST=menu` / `SELFTEST=fluidmenu` /
`SELFTEST=itemslot` / `SELFTEST=pocket` / `SELFTEST=pocketrecipe` /
`SELFTEST=itemcollector` / `SELFTEST=sensor` / `SELFTEST=clicker` flip one assertion each.
