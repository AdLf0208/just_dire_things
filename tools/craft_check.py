#!/usr/bin/env python3
"""Craft this port's carried recipes in a real crafting table.

Called by `tools/e2e.sh` with the open game's control socket (the harness's
crafting table exposes the 3x3 grid as slots 100-108 and the result as 200
through `ctl screen`; a slot click needs the rendered layout, which is why
the e2e launches `--offscreen`). Adapted from the coal-generator pattern in
`ports/actuallyadditions/tools/craft_check.py`.

Phases (the jar's recipes, `data/justdirethings/recipe/`):
  A  `recipe give @s justdirethings:coal_t1_9x9` unlocks exactly one recipe;
  B  nine Primal Coal craft one `coalblock_t1`, all nine consumed;
  C  one `coalblock_t1` unpacks (shapeless) to nine Primal Coal;
  D  nine vanilla charcoal craft one `justdirethings:charcoal` block;
  E  control: eight Primal Coal leave the result empty (no wildcard);
  F  (gap 13) the generator's `iri`/`cfc`/`iri` grid crafts one generator;
  G  control: that pattern with three ingots crafts nothing;
  K  (gap 9's ferricore subset) each ferricore tool's jar grid crafts its
     tool and consumes every ingredient, and the crafted stack carries the
     tier's `minecraft:max_damage` (500; the bow's own 250);
  L  control: an unregistered tool id (`ferricore_hammer`) is refused;
  M  (gap 9's ferricore armour) each armour piece's jar grid crafts it,
     every ingredient consumed, and the crafted stack carries its
     `minecraft:max_damage` (helmet 165, chestplate 240, leggings 225,
     boots 195: `ArmorItem.Type.getDurability(15)`);
  N  (gap 9's ferricore armour) each piece goes on its armour slot and reads
     back from the worn armour; the worn attribute TOTAL is not asserted:
     the pin's equipment recollect reads one piece stale for the chest and
     feet slots (measured, see notes.md);
  O  control: an unregistered armour id (`ferricore_gauntlets`) is refused;
  P  (the ferricore block family) nine ingots craft one `ferricore_block`
     (all consumed) and one block unpacks to nine ingots;
  Q  a placed `ferricore_block` reads back from the world, is broken in
     survival (a creative break drops nothing) and the loot table's block is
     recovered and unpacked back to nine ingots;
  R  control: an unregistered block id (`ferricore_block_t2`) is refused;
  S  (top-up) the Pocket Generator's jar recipe (`iri`/`cfc`/`iri`: ferricore
     ingot, redstone block, coal, furnace) crafts one Pocket Generator with
     every ingredient consumed; SELFTEST=pocketrecipe inverts that assertion
     (the normal state is the crafted output, so the inversion must fail).
  T  (slice 25, gap 6) the Item Collector's jar recipe (` d `/`heh`/`fff`:
     diamond, two hoppers, ender pearl, three ferricore ingots) crafts one
     Item Collector with every ingredient consumed. First: its setup clears
     the inventory, so every later crafted item is made after it.
  U  (slice 26, gap 6) the Simple Sensor's jar recipe (`fdf`/`lol`/`frf`:
     four ferricore ingots, an ender eye, two lapis lazuli, an observer and
     redstone) crafts one Simple Sensor with every ingredient consumed.
  V  (slice 27, gap 6) the Clicker's jar recipe (`fdf`/`lol`/`frf`: four
     ferricore ingots, an ender eye, two lapis lazuli, a dispenser and
     redstone) crafts one Clicker with every ingredient consumed.

    python3 tools/craft_check.py SOCK CTL X Y Z
"""
import json
import os
import subprocess
import sys

# Gap 9's ferricore armour, worn-slot check: each piece must land in its
# armour slot and read back. The worn attribute TOTAL is not asserted: the
# pin's equipment recollect reads one piece stale for the chest and feet
# slots (measured, notes.md).
ARMOUR_SLOTS = [
    ("justdirethings:ferricore_helmet", "armor.head"),
    ("justdirethings:ferricore_chestplate", "armor.chest"),
    ("justdirethings:ferricore_leggings", "armor.legs"),
    ("justdirethings:ferricore_boots", "armor.feet"),
]

GRID = list(range(100, 109))
RESULT = 200

# The ferricore block family (gap 13's follow-up): the compression pair, the
# storage-block id and the unregistered control. The jar's loot table drops
# the block itself, so the ingot restoration is the block's unpack recipe
# applied to what the break recovered.
FERRICORE_INGOT = "justdirethings:ferricore_ingot"
FERRICORE_BLOCK = "justdirethings:ferricore_block"
FERRICORE_BLOCK_T2 = "justdirethings:ferricore_block_t2"
BLOCK_SELFTEST = os.environ.get("SELFTEST") == "ferricore_block"

# Top-up: the Pocket Generator's jar recipe. The inversion is the same shape as
# the block selftest: the normal state is that the grid crafted the item, so the
# inverted assertion must fail.
POCKET = "justdirethings:pocket_generator"
POCKET_SELFTEST = os.environ.get("SELFTEST") == "pocketrecipe"

# Gap 9's ferricore subset: the six base tools, each the jar's own shaped
# recipe (ferricore ingots + sticks; the bow uses string). The expected
# `minecraft:max_damage` is GooTier.FERRICORE's 500 (`uses`), the bow's own
# 250 (`new Properties().durability(250)`); it is read back from the crafted
# stack as the one asserted component, the rest of the tier patch (speed 7.0,
# attack damage bonus 2.5, enchantability 15, repair ingot) being declared in
# `data/justdirethings/horizon/item/<tool>.json`.
TOOL_CRAFTS = [
    (
        "ferricore_pickaxe",
        {"justdirethings:ferricore_ingot": 3, "minecraft:stick": 2},
        [("justdirethings:ferricore_ingot", [100, 101, 102]), ("minecraft:stick", [104, 107])],
        500,
    ),
    (
        "ferricore_axe",
        {"justdirethings:ferricore_ingot": 3, "minecraft:stick": 2},
        [("justdirethings:ferricore_ingot", [100, 101, 103]), ("minecraft:stick", [104, 107])],
        500,
    ),
    (
        "ferricore_shovel",
        {"justdirethings:ferricore_ingot": 1, "minecraft:stick": 2},
        [("justdirethings:ferricore_ingot", [101]), ("minecraft:stick", [104, 107])],
        500,
    ),
    (
        "ferricore_hoe",
        {"justdirethings:ferricore_ingot": 2, "minecraft:stick": 2},
        [("justdirethings:ferricore_ingot", [100, 101]), ("minecraft:stick", [104, 107])],
        500,
    ),
    (
        "ferricore_sword",
        {"justdirethings:ferricore_ingot": 2, "minecraft:stick": 1},
        [("justdirethings:ferricore_ingot", [101, 104]), ("minecraft:stick", [107])],
        500,
    ),
    (
        "bow_ferricore",
        {"justdirethings:ferricore_ingot": 3, "minecraft:string": 3},
        [("minecraft:string", [100, 103, 106]), ("justdirethings:ferricore_ingot", [101, 105, 107])],
        250,
    ),
]

# Gap 9's ferricore armour: the jar's four shaped recipes (all ferricore
# ingots) and the `minecraft:max_damage` the crafted stack must carry. The
# tier's durability multiplier is 15 (`ArmorItem.Type.getDurability(15)` in
# FerricoreHelmet and siblings), so helmet 11x15, chestplate 16x15,
# leggings 15x15, boots 13x15. The ArmorTiers enchantability (9) and armour
# points (2/6/5/2) are declared in `data/justdirethings/horizon/item/`.
ARMOUR_CRAFTS = [
    # pattern fff / f f
    ("ferricore_helmet", 5, [100, 101, 102, 103, 105], 165),
    # pattern f f / fff / fff
    ("ferricore_chestplate", 8, [100, 102, 103, 104, 105, 106, 107, 108], 240),
    # pattern fff / f f / f f
    ("ferricore_leggings", 7, [100, 101, 102, 103, 105, 106, 108], 225),
    # pattern f f / f f
    ("ferricore_boots", 4, [100, 102, 103, 105], 195),
]



def main() -> int:
    if len(sys.argv) != 6:
        raise SystemExit(__doc__)
    sock, ctl, x, y, z = sys.argv[1:]

    def run(*args: str):
        out = subprocess.run([ctl, "--socket", sock, *args], text=True, capture_output=True)
        try:
            return json.loads(out.stdout)
        except json.JSONDecodeError:
            raise SystemExit(f"ctl {' '.join(args)}: {out.stdout}{out.stderr}")

    def wait(ticks: int = 4) -> None:
        run("wait", str(ticks))

    def slots() -> list:
        screen = run("screen")
        if "slots" not in screen:
            raise SystemExit(f"FAIL: no menu is open: {json.dumps(screen)[:300]}")
        return screen["slots"]

    def find(item: str) -> int:
        for slot in slots():
            if slot.get("item") == item:
                return slot["slot"]
        raise SystemExit(f"FAIL: the inventory holds no {item} for the grid")

    def result():
        for slot in slots():
            if slot["slot"] == RESULT and slot.get("item"):
                return slot
        return None

    def grid_empty() -> bool:
        return all(not s.get("item") for s in slots() if 100 <= s["slot"] <= 108)

    def count(item: str) -> int:
        return run("inventory").get("counts", {}).get(item, 0)

    failures: list[str] = []

    def setup(ingredients: list[tuple[str, int]]) -> None:
        try:
            run("close")
        except SystemExit:
            pass
        wait(4)
        run("setblock", str(x), str(y), str(z), "minecraft:air")
        run("setblock", str(x), str(y), str(z), "minecraft:crafting_table")
        wait(2)
        run("command", f"tp @s {float(x) - 2.5} {float(y)} {float(z) + 0.5}")
        wait(3)
        run("command", "clear @s")
        for item, n in ingredients:
            run("give", item, str(n))
        wait(3)
        run("look-at-block", str(x), str(y), str(z), "up")
        wait(2)
        clicked = run("interact", str(x), str(y), str(z))
        print(f"  interact {x},{y},{z}: {json.dumps(clicked)}")
        wait(5)
        screen = run("screen")
        if screen.get("craft_size") != 3:
            raise SystemExit(
                "FAIL: the crafting table did not open a 3x3 grid "
                f"(screen {screen.get('screen')!r}): {json.dumps(screen)[:300]}"
            )

    def place(item: str, targets: list[int]) -> None:
        for target in targets:
            origin = find(item)
            run("click-slot", str(origin))
            wait(1)
            run("click-slot", str(target), "right")
            wait(1)
            run("click-slot", str(origin))
            wait(1)

    def poll_result(tries: int = 10):
        # The result slot recomputes after the last grid change; poll briefly
        # instead of trusting the first read (the generatort1 grid read back
        # correct but the result had not landed on the first read once).
        got = result()
        for _ in range(tries):
            if got is not None:
                return got
            wait(2)
            got = result()
        return got

    def craft(label, ingredients, placements, left, result_item, want=1, shot=None, max_damage=None):
        setup(ingredients)
        for item, cells in placements:
            place(item, cells)
        got = poll_result()
        print(f"  {label}: result {json.dumps(got)}")
        if not got or got.get("item") != result_item or got.get("count") != want:
            grid = [s for s in slots() if 100 <= s["slot"] <= 108]
            failures.append(f"{label}: expected {want} {result_item}, got {got} (grid {json.dumps(grid)})")
            return
        if max_damage is not None and got.get("max_damage") != max_damage:
            failures.append(
                f"{label}: the crafted stack's max_damage is {got.get('max_damage')}, expected {max_damage}: {json.dumps(got)}"
            )
        if shot and os.environ.get("SHOT_DIR"):
            path = os.path.join(os.environ["SHOT_DIR"], shot)
            try:
                run("screenshot", path)
                print(f"  screenshot: {shot} captured (exported e2e-shots artifact)")
            except SystemExit as exc:
                print(f"  screenshot: {shot} NOT captured ({exc})")
        run("click-slot", str(RESULT), "shift")
        wait(5)
        if not grid_empty():
            failures.append(f"{label}: the grid still holds ingredients after the craft")
        for item, want_n in left.items():
            got_n = count(item)
            if got_n != want_n:
                failures.append(f"{label}: {item} is {got_n} after the craft, expected {want_n} (ingredients must be consumed)")

    def empty_control(label, ingredients, placements):
        setup(ingredients)
        for item, cells in placements:
            place(item, cells)
        got = poll_result()
        print(f"  {label}: result {json.dumps(got)}")
        if got is not None:
            failures.append(f"{label}: the control crafted {got.get('item')} x{got.get('count')}")

    # T (slice 25, gap 6): the Item Collector's jar recipe - a diamond, two
    # hoppers, an ender pearl and three ferricore ingots in the jar's
    # ` d `/`heh`/`fff` grid (JustDireRecipes). First, because its setup clears
    # the inventory: every later crafted item (the generator the e2e places
    # and burns, the pocket its menu leg reads) is made after it.
    reply = run("command", "recipe give @s justdirethings:itemcollector")
    text = " ".join(reply.get("chat", []))
    print(f"  recipe give justdirethings:itemcollector -> {json.dumps(reply)}")
    if "Unlocked 1 recipe" not in text:
        failures.append(f"recipe give did not unlock itemcollector (absent or invalid): {text}")
    craft(
        "itemcollector from 1 diamond + 2 hoppers + 1 ender pearl + 3 ferricore ingots",
        [
            ("minecraft:diamond", 1),
            ("minecraft:hopper", 2),
            ("minecraft:ender_pearl", 1),
            (FERRICORE_INGOT, 3),
        ],
        [
            ("minecraft:diamond", [101]),
            ("minecraft:hopper", [103, 105]),
            ("minecraft:ender_pearl", [104]),
            (FERRICORE_INGOT, [106, 107, 108]),
        ],
        {
            "minecraft:diamond": 0,
            "minecraft:hopper": 0,
            "minecraft:ender_pearl": 0,
            FERRICORE_INGOT: 0,
            "justdirethings:itemcollector": 1,
        },
        "justdirethings:itemcollector",
    )

    # U (slice 26, gap 6): the Simple Sensor's jar recipe - fdf/lol/frf with
    # ferricore ingots, an ender eye, lapis lazuli, an observer and redstone
    # (JustDireRecipes).
    reply = run("command", "recipe give @s justdirethings:sensort1")
    text = " ".join(reply.get("chat", []))
    print(f"  recipe give justdirethings:sensort1 -> {json.dumps(reply)}")
    if "Unlocked 1 recipe" not in text:
        failures.append(f"recipe give did not unlock sensort1 (absent or invalid): {text}")
    craft(
        "sensort1 from 4 ferricore_ingot + 1 ender_eye + 2 lapis_lazuli + 1 observer + 1 redstone",
        [
            (FERRICORE_INGOT, 4),
            ("minecraft:ender_eye", 1),
            ("minecraft:lapis_lazuli", 2),
            ("minecraft:observer", 1),
            ("minecraft:redstone", 1),
        ],
        [
            (FERRICORE_INGOT, [100, 102, 106, 108]),
            ("minecraft:ender_eye", [101]),
            ("minecraft:lapis_lazuli", [103, 105]),
            ("minecraft:observer", [104]),
            ("minecraft:redstone", [107]),
        ],
        {
            FERRICORE_INGOT: 0,
            "minecraft:ender_eye": 0,
            "minecraft:lapis_lazuli": 0,
            "minecraft:observer": 0,
            "minecraft:redstone": 0,
            "justdirethings:sensort1": 1,
        },
        "justdirethings:sensort1",
    )

    # V (slice 27, gap 6): the Clicker's jar recipe - fdf/lol/frf with four
    # ferricore ingots, an ender eye, two lapis lazuli, a dispenser and
    # redstone (JustDireRecipes).
    reply = run("command", "recipe give @s justdirethings:clickert1")
    text = " ".join(reply.get("chat", []))
    print(f"  recipe give justdirethings:clickert1 -> {json.dumps(reply)}")
    if "Unlocked 1 recipe" not in text:
        failures.append(f"recipe give did not unlock clickert1 (absent or invalid): {text}")
    craft(
        "clickert1 from 4 ferricore_ingot + 1 ender_eye + 2 lapis_lazuli + 1 dispenser + 1 redstone",
        [
            (FERRICORE_INGOT, 4),
            ("minecraft:ender_eye", 1),
            ("minecraft:lapis_lazuli", 2),
            ("minecraft:dispenser", 1),
            ("minecraft:redstone", 1),
        ],
        [
            (FERRICORE_INGOT, [100, 102, 106, 108]),
            ("minecraft:ender_eye", [101]),
            ("minecraft:lapis_lazuli", [103, 105]),
            ("minecraft:dispenser", [104]),
            ("minecraft:redstone", [107]),
        ],
        {
            FERRICORE_INGOT: 0,
            "minecraft:ender_eye": 0,
            "minecraft:lapis_lazuli": 0,
            "minecraft:dispenser": 0,
            "minecraft:redstone": 0,
            "justdirethings:clickert1": 1,
        },
        "justdirethings:clickert1",
    )

    # W (slice 28, gap 6): the Dropper's jar recipe - fdf/lol/frf with four
    # ferricore ingots, two redstone, two lapis lazuli and a vanilla dropper
    # (JustDireRecipes).
    reply = run("command", "recipe give @s justdirethings:droppert1")
    text = " ".join(reply.get("chat", []))
    print(f"  recipe give justdirethings:droppert1 -> {json.dumps(reply)}")
    if "Unlocked 1 recipe" not in text:
        failures.append(f"recipe give did not unlock droppert1 (absent or invalid): {text}")
    craft(
        "droppert1 from 4 ferricore_ingot + 2 redstone + 2 lapis_lazuli + 1 dropper",
        [
            (FERRICORE_INGOT, 4),
            ("minecraft:redstone", 2),
            ("minecraft:lapis_lazuli", 2),
            ("minecraft:dropper", 1),
        ],
        [
            (FERRICORE_INGOT, [100, 102, 106, 108]),
            ("minecraft:redstone", [101, 107]),
            ("minecraft:lapis_lazuli", [103, 105]),
            ("minecraft:dropper", [104]),
        ],
        {
            FERRICORE_INGOT: 0,
            "minecraft:redstone": 0,
            "minecraft:lapis_lazuli": 0,
            "minecraft:dropper": 0,
            "justdirethings:droppert1": 1,
        },
        "justdirethings:droppert1",
    )

    # A: the recipe book knows the compression recipe.
    reply = run("command", "recipe give @s justdirethings:coal_t1_9x9")
    text = " ".join(reply.get("chat", []))
    print(f"  recipe give justdirethings:coal_t1_9x9 -> {json.dumps(reply)}")
    if "Unlocked 1 recipe" not in text:
        failures.append(f"recipe give did not unlock coal_t1_9x9 (absent or invalid): {text}")

    # B: nine Primal Coal -> one Primal Coal Block, all consumed.
    craft(
        "coalblock_t1 from 9 coal_t1",
        [("justdirethings:coal_t1", 9)],
        [("justdirethings:coal_t1", GRID)],
        {"justdirethings:coal_t1": 0, "justdirethings:coalblock_t1": 1},
        "justdirethings:coalblock_t1",
    )
    # C: one block unpacks to nine Primal Coal.
    craft(
        "9 coal_t1 from coalblock_t1",
        [("justdirethings:coalblock_t1", 1)],
        [("justdirethings:coalblock_t1", [100])],
        {"justdirethings:coalblock_t1": 0, "justdirethings:coal_t1": 9},
        "justdirethings:coal_t1",
        want=9,
    )
    # D: nine vanilla charcoal -> one charcoal block.
    craft(
        "charcoal block from 9 minecraft:charcoal",
        [("minecraft:charcoal", 9)],
        [("minecraft:charcoal", GRID)],
        {"minecraft:charcoal": 0, "justdirethings:charcoal": 1},
        "justdirethings:charcoal",
    )
    # E: eight coals craft nothing.
    empty_control(
        "control: 8 coal_t1 in 8 cells",
        [("justdirethings:coal_t1", 8)],
        [("justdirethings:coal_t1", GRID[:8])],
    )

    # F (gap 13, ferricore chain): the generator recipe book knows the recipe.
    reply = run("command", "recipe give @s justdirethings:generatort1")
    text = " ".join(reply.get("chat", []))
    print(f"  recipe give justdirethings:generatort1 -> {json.dumps(reply)}")
    if "Unlocked 1 recipe" not in text:
        failures.append(f"recipe give did not unlock generatort1 (absent or invalid): {text}")

    # G control: the full pattern minus one ferricore ingot crafts nothing
    # (the slice-3 8-coals pattern: a missing ingredient is not a wildcard).
    empty_control(
        "control: generatort1 pattern with 3 ferricore_ingot",
        [
            ("justdirethings:ferricore_ingot", 3),
            ("minecraft:coal", 2),
            ("minecraft:redstone", 2),
            ("minecraft:blast_furnace", 1),
        ],
        [
            ("justdirethings:ferricore_ingot", [100, 102, 106]),
            ("minecraft:redstone", [101, 107]),
            ("minecraft:coal", [103, 105]),
            ("minecraft:blast_furnace", [104]),
        ],
    )
    # K (gap 9's ferricore subset): each ferricore tool crafts from its jar grid
    # and the crafted stack carries the tier's max_damage.
    for label, ingredients, placements, max_damage in TOOL_CRAFTS:
        reply = run("command", f"recipe give @s justdirethings:{label}")
        text = " ".join(reply.get("chat", []))
        print(f"  recipe give justdirethings:{label} -> {json.dumps(reply)}")
        if "Unlocked 1 recipe" not in text:
            failures.append(f"recipe give did not unlock {label} (absent or invalid): {text}")
        want_left = {item: 0 for item in ingredients}
        want_left[f"justdirethings:{label}"] = 1
        craft(
            f"{label} from {', '.join(f'{n} {i}' for i, n in ingredients.items())}",
            list(ingredients.items()),
            placements,
            want_left,
            f"justdirethings:{label}",
            shot=f"{label}.png",
            max_damage=max_damage,
        )
    # L control: a tool id the jar does not have is refused.
    reply = run("command", "give @s justdirethings:ferricore_hammer")
    text = " ".join(reply.get("chat", []))
    print(f"  control: give justdirethings:ferricore_hammer -> {json.dumps(reply)}")
    if "Unknown item" not in text:
        failures.append(f"control: an unregistered tool id was not refused: {text}")

    # M (gap 9's ferricore armour): each piece crafts from its jar grid, every
    # ingredient consumed, and the crafted stack carries its max_damage.
    for label, ingots, cells, max_damage in ARMOUR_CRAFTS:
        reply = run("command", f"recipe give @s justdirethings:{label}")
        text = " ".join(reply.get("chat", []))
        print(f"  recipe give justdirethings:{label} -> {json.dumps(reply)}")
        if "Unlocked 1 recipe" not in text:
            failures.append(f"recipe give did not unlock {label} (absent or invalid): {text}")
        craft(
            f"{label} from {ingots} justdirethings:ferricore_ingot",
            [("justdirethings:ferricore_ingot", ingots)],
            [("justdirethings:ferricore_ingot", cells)],
            {"justdirethings:ferricore_ingot": 0, f"justdirethings:{label}": 1},
            f"justdirethings:{label}",
            shot=f"{label}.png",
            max_damage=max_damage,
        )

    # N: each piece goes on its slot and reads back from the worn armour.
    for item, slot in ARMOUR_SLOTS:
        run("command", f"item replace entity @s {slot} with {item}")
        wait(3)
        armour = run("inventory").get("armor", [])
        part = slot.split(".")[-1]
        worn = next((a.get("item") for a in armour if isinstance(a, dict) and a.get("part") == part), None)
        print(f"  worn {item} in {slot}: armour slots {json.dumps(armour)}")
        if worn is None or str(worn).split(":")[-1] != item.split(":")[-1]:
            failures.append(f"worn {item}: the {slot} slot reads {worn!r}, not the piece: {json.dumps(armour)}")
        run("command", f"item replace entity @s {slot} with minecraft:air")
        wait(2)

    # O control: an armour id the jar does not have is refused.
    reply = run("command", "give @s justdirethings:ferricore_gauntlets")
    text = " ".join(reply.get("chat", []))
    print(f"  control: give justdirethings:ferricore_gauntlets -> {json.dumps(reply)}")
    if "Unknown item" not in text:
        failures.append(f"control: an unregistered armour id was not refused: {text}")

    # P (the ferricore block family): the jar's compression pair. The recipe
    # book knows the shaped 9-ingot recipe, nine ingots craft one block with
    # every ingredient consumed, and the block unpacks (shapeless) to nine.
    reply = run("command", "recipe give @s justdirethings:ferricore_ingot_9x9")
    text = " ".join(reply.get("chat", []))
    print(f"  recipe give justdirethings:ferricore_ingot_9x9 -> {json.dumps(reply)}")
    if "Unlocked 1 recipe" not in text:
        failures.append(f"recipe give did not unlock ferricore_ingot_9x9 (absent or invalid): {text}")
    craft(
        "ferricore_block from 9 ferricore_ingot",
        [(FERRICORE_INGOT, 9)],
        [(FERRICORE_INGOT, GRID)],
        {FERRICORE_INGOT: 0, FERRICORE_BLOCK: 1},
        FERRICORE_BLOCK,
    )
    craft(
        "9 ferricore_ingot from ferricore_block",
        [(FERRICORE_BLOCK, 1)],
        [(FERRICORE_BLOCK, [100])],
        {FERRICORE_BLOCK: 0, FERRICORE_INGOT: 9},
        FERRICORE_INGOT,
        want=9,
    )

    # Q: the block in the world. Craft one more, place it, read it back, and
    # break it in survival: a creative break drops nothing, so the loot table
    # would be unproven there. The recovered block then unpacks to the nine
    # ingots the cycle started from.
    craft(
        "ferricore_block again for the world leg",
        [(FERRICORE_INGOT, 9)],
        [(FERRICORE_INGOT, GRID)],
        {FERRICORE_INGOT: 0, FERRICORE_BLOCK: 1},
        FERRICORE_BLOCK,
    )
    run("close")
    wait(4)
    run("setblock", str(x), str(y), str(z), FERRICORE_BLOCK)
    wait(4)
    got = run("block", str(x), str(y), str(z))
    name = got.get("name") or got.get("block")
    print(f"  placed ferricore_block at {x},{y},{z}: {json.dumps(got)}")
    if BLOCK_SELFTEST:
        print("  SELFTEST: expecting the placed block to read ferricore_block_t2 (this must fail)")
    want_name = FERRICORE_BLOCK_T2 if BLOCK_SELFTEST else FERRICORE_BLOCK
    if name != want_name:
        marker = " (selftest: must fail)" if BLOCK_SELFTEST else ""
        failures.append(f"the placed block reads {name!r}, expected {want_name!r}: {json.dumps(got)}{marker}")
    # Diagnostics for the loot leg (printed, not asserted): does the game see
    # the block in the jar's pickaxe tag, and does the loot table itself yield
    # the block? A later vanilla iron_block break is the harness differential.
    reply = run("command", f"execute if block {x} {y} {z} #minecraft:mineable/pickaxe")
    print(f"  execute if block {x} {y} {z} #minecraft:mineable/pickaxe: {json.dumps(reply)}")
    reply = run("command", f"loot give @s loot {FERRICORE_BLOCK.replace(':',':blocks/')}")
    print(f"  loot give @s loot {FERRICORE_BLOCK.replace(':',':blocks/')}: {json.dumps(reply)}")
    probed = count(FERRICORE_BLOCK)
    print(f"  ferricore_block after the loot-table probe: {probed}")
    if probed:
        run("command", f"clear @s {FERRICORE_BLOCK}")
        wait(2)
    if os.environ.get("SHOT_DIR"):
        path = os.path.join(os.environ["SHOT_DIR"], "ferricore_block.png")
        try:
            run("screenshot", path)
            print("  screenshot: ferricore_block.png captured (exported e2e-shots artifact)")
        except SystemExit as exc:
            print(f"  screenshot: ferricore_block.png NOT captured ({exc})")
    # The crafted block above is still in the inventory: clear it, so the count
    # after the break can only come from the loot table (otherwise a break that
    # dropped nothing would still read one and the assertion could not fail).
    cleared = run("command", f"clear @s {FERRICORE_BLOCK}")
    print(f"  clear @s {FERRICORE_BLOCK}: {json.dumps(cleared)}")
    wait(2)
    run("command", "gamemode survival @p")
    wait(2)
    run("give", "minecraft:diamond_pickaxe", "1")
    wait(2)
    run("select", "minecraft:diamond_pickaxe")
    wait(2)
    try:
        reply = run("break", str(x), str(y), str(z), "--timeout", "30")
        print(f"  break reply: {json.dumps(reply)}")
    except SystemExit as exc:
        failures.append(f"breaking the placed ferricore_block failed: {exc}")
    wait(20)
    after = run("block", str(x), str(y), str(z))
    print(f"  after the break: {json.dumps(after)}")
    if (after.get("name") or after.get("block")) != "minecraft:air":
        failures.append(f"the placed ferricore_block did not break: {json.dumps(after)}")
    run("command", f"tp @s {float(x) + 0.5} {float(y)} {float(z) + 0.5}")
    wait(10)
    recovered = count(FERRICORE_BLOCK)
    for _ in range(5):
        if recovered == 1:
            break
        wait(10)
        recovered = count(FERRICORE_BLOCK)
    print(f"  ferricore_block recovered from the break: {recovered}")
    if recovered != 1:
        failures.append(f"the break dropped {recovered} ferricore_block, expected 1 (the loot table)")
    run("command", "gamemode creative @p")
    wait(2)
    if recovered == 1:
        run("close")
        wait(2)
        run("setblock", str(x), str(y), str(z), "minecraft:crafting_table")
        wait(2)
        run("command", f"tp @s {float(x) - 2.5} {float(y)} {float(z) + 0.5}")
        wait(3)
        run("look-at-block", str(x), str(y), str(z), "up")
        wait(2)
        run("interact", str(x), str(y), str(z))
        wait(5)
        place(FERRICORE_BLOCK, [100])
        got = poll_result()
        print(f"  unpack of the recovered block: result {json.dumps(got)}")
        if not got or got.get("item") != FERRICORE_INGOT or got.get("count") != 9:
            failures.append(f"the recovered ferricore_block did not unpack to 9 ingots: {got}")
        else:
            run("click-slot", str(RESULT), "shift")
            wait(5)
            ingots = count(FERRICORE_INGOT)
            print(f"  ferricore_ingot after unpacking the recovered block: {ingots}")
            if ingots != 9:
                failures.append(f"the unpack of the recovered block left {ingots} ferricore_ingot, expected 9")

    # R control: a block id the jar does not have is refused.
    reply = run("command", f"give @s {FERRICORE_BLOCK_T2}")
    text = " ".join(reply.get("chat", []))
    print(f"  control: give {FERRICORE_BLOCK_T2} -> {json.dumps(reply)}")
    if "Unknown item" not in text:
        failures.append(f"control: an unregistered block id was not refused: {text}")

    # S (top-up): the Pocket Generator's jar recipe. The jar grid is
    # iri/cfc/iri with i = ferricore ingot, r = redstone block, c = coal and
    # f = furnace (JustDireRecipes.java:417); every ingredient is already
    # carried. The crafted item then opens its menu and takes one coal into
    # its fuel slot - the item's own container, the menu slice 21 proved.
    reply = run("command", "recipe give @s justdirethings:pocket_generator")
    text = " ".join(reply.get("chat", []))
    print(f"  recipe give justdirethings:pocket_generator -> {json.dumps(reply)}")
    if "Unlocked 1 recipe" not in text:
        failures.append(f"recipe give did not unlock pocket_generator (absent or invalid): {text}")
    craft(
        "pocket_generator from 4 ferricore_ingot + 2 redstone_block + 2 coal + 1 furnace",
        [
            ("justdirethings:ferricore_ingot", 4),
            ("minecraft:redstone_block", 2),
            ("minecraft:coal", 2),
            ("minecraft:furnace", 1),
        ],
        [
            ("justdirethings:ferricore_ingot", [100, 102, 106, 108]),
            ("minecraft:redstone_block", [101, 107]),
            ("minecraft:coal", [103, 105]),
            ("minecraft:furnace", [104]),
        ],
        {
            "justdirethings:ferricore_ingot": 0,
            "minecraft:redstone_block": 0,
            "minecraft:coal": 0,
            "minecraft:furnace": 0,
            POCKET: 1,
        },
        POCKET,
    )
    if POCKET_SELFTEST:
        print("  SELFTEST: expecting the pocket grid to have crafted no Pocket Generator (this must fail)")
        if count(POCKET) >= 1:
            failures.append(
                "SELFTEST flipped: the pocket grid crafted a Pocket Generator, as it should (selftest: must fail)"
            )
    # The crafted item's menu: hold it, give one coal, open the menu on a
    # right-click and click the coal into the fuel slot (the menu's container
    # slot 300). The pocket lands wherever the shift-click put it, so move it
    # to the hotbar first (the helper `hold_carried` does the same in e2e.sh).
    run("close")
    wait(4)
    inv = run("inventory")
    if not any(s.get("item") == POCKET for s in inv.get("hotbar", [])):
        origin = next((s["slot"] for s in inv.get("main", []) if s.get("item") == POCKET), None)
        if origin is None:
            failures.append(f"the crafted {POCKET} is in no inventory slot: {json.dumps(inv)[:300]}")
        else:
            run("command", "item replace entity @s hotbar.8 with minecraft:air")
            wait(2)
            run("command", f"item replace entity @s hotbar.8 from entity @s container.{origin}")
            wait(4)
    run("command", "item replace entity @s hotbar.7 with minecraft:coal 1")
    wait(4)
    run("select", POCKET)
    run("look", "180", "-90")
    wait(2)
    screen = {}
    for _ in range(3):
        screen = run("screen")
        if screen.get("screen") == "container":
            break
        if screen.get("screen") != "playing":
            run("close")
            wait(4)
        run("use-item")
        wait(8)
    print(f"  crafted Pocket Generator menu: {json.dumps(screen)[:300]}")
    if screen.get("screen") != "container":
        failures.append(f"the crafted Pocket Generator opened no menu: {json.dumps(screen)[:300]}")
    else:
        run("click-slot", "7")
        wait(2)
        run("click-slot", "300")
        wait(4)
        fuel = next((s for s in slots() if s["slot"] == 300), None)
        print(f"  crafted Pocket Generator fuel slot: {json.dumps(fuel)}")
        if not fuel or fuel.get("item") != "minecraft:coal":
            failures.append(f"the coal did not reach the crafted Pocket Generator's fuel slot: {json.dumps(fuel)}")
        if os.environ.get("SHOT_DIR"):
            path = os.path.join(os.environ["SHOT_DIR"], "pocket-menu-crafted.png")
            try:
                run("screenshot", path)
                print("  screenshot: pocket-menu-crafted.png captured (exported e2e-shots artifact)")
            except SystemExit as exc:
                print(f"  screenshot: pocket-menu-crafted.png NOT captured ({exc})")
        run("close")
        wait(4)

    # H: the jar's grid verbatim (iri/cfc/iri) crafts one Simple Coal
    # Generator, every ingredient consumed. Runs last so the crafted
    # generator stays in the inventory for e2e.sh's place-and-burn leg.
    craft(
        "generatort1 from 4 ferricore_ingot + 2 coal + 2 redstone + 1 blast_furnace",
        [
            ("justdirethings:ferricore_ingot", 4),
            ("minecraft:coal", 2),
            ("minecraft:redstone", 2),
            ("minecraft:blast_furnace", 1),
        ],
        [
            ("justdirethings:ferricore_ingot", [100, 102, 106, 108]),
            ("minecraft:redstone", [101, 107]),
            ("minecraft:coal", [103, 105]),
            ("minecraft:blast_furnace", [104]),
        ],
        {
            "justdirethings:ferricore_ingot": 0,
            "minecraft:coal": 0,
            "minecraft:redstone": 0,
            "minecraft:blast_furnace": 0,
            "justdirethings:generatort1": 1,
        },
        "justdirethings:generatort1",
    )

    # I/J (gap 13 acquisition): the jar's cooking chain in a real furnace and
    # blast furnace — raw_ferricore in the input slot, coal in the fuel slot,
    # one ferricore_ingot out and the raw consumed. `item replace block`
    # writes the slots the way put_fuel does for the generator; the container
    # readback is searched recursively so the slot layout is not assumed.
    def container_holds(node, item: str) -> bool:
        if isinstance(node, dict):
            if any(
                isinstance(node.get(k), str) and node[k].endswith(item)
                for k in ("item", "id", "name")
            ):
                return True
            return any(container_holds(v, item) for v in node.values())
        if isinstance(node, list):
            return any(container_holds(v, item) for v in node)
        return False

    def smelt_leg(label, block, fx, fy, fz, ticks):
        run("setblock", str(fx), str(fy), str(fz), block)
        wait(4)
        run(
            "command",
            f"item replace block {fx} {fy} {fz} container.0 with justdirethings:raw_ferricore 1",
        )
        run(
            "command",
            f"item replace block {fx} {fy} {fz} container.1 with minecraft:coal 1",
        )
        wait(ticks)
        got = run("container", str(fx), str(fy), str(fz))
        print(f"  {label}: container {json.dumps(got)}")
        if not container_holds(got, "justdirethings:ferricore_ingot"):
            failures.append(f"{label}: no ferricore_ingot in the output after {ticks} ticks: {json.dumps(got)[:400]}")
        if container_holds(got, "justdirethings:raw_ferricore"):
            failures.append(f"{label}: the raw_ferricore was not consumed: {json.dumps(got)[:400]}")

    for recipe in ("ferricore_ingot_smelted", "ferricore_ingot_blasted"):
        reply = run("command", f"recipe give @s justdirethings:{recipe}")
        text = " ".join(reply.get("chat", []))
        print(f"  recipe give justdirethings:{recipe} -> {json.dumps(reply)}")
        if "Unlocked 1 recipe" not in text:
            failures.append(f"recipe give did not unlock {recipe} (absent or invalid): {text}")

    smelt_leg("smelting: furnace", "minecraft:furnace", int(x) + 2, int(y), int(z) + 2, 280)
    smelt_leg("blasting: blast_furnace", "minecraft:blast_furnace", int(x) + 4, int(y), int(z) + 2, 180)

    for failure in failures:
        print(f"FAIL: {failure}", file=sys.stderr)
    if failures:
        return 1
    print("PASS: coalblock_t1 crafted from 9 Primal Coal (all consumed), unpacked to 9, charcoal block crafted from 9 vanilla charcoal, 8 coals crafted nothing, the generatort1 pattern with only 3 ferricore ingots crafted nothing, the full iri/cfc/iri grid crafted 1 Simple Coal Generator with every ingredient consumed, the six ferricore tools crafted from their jar grids with every ingredient consumed and their crafted stacks carrying the tier's max_damage (500; the bow 250), the four ferricore armour pieces crafted from their jar grids with every ingredient consumed and their crafted stacks carrying 165/240/225/195 max_damage, each of the four armour pieces went on its armour slot and read back (the pin's worn-attribute recollect is stale for chest/feet, recorded in notes.md), unregistered tool and armour ids were refused, the ferricore block crafted from 9 ingots (all consumed) and unpacked to 9, a placed ferricore block read back from the world and broke in survival with the loot table's block recovered and unpacked back to 9 ingots, an unregistered block id was refused, and raw_ferricore smelted and blasted to ferricore_ingot with the raw consumed, and the Pocket Generator's iri/cfc/iri grid (ferricore ingot, redstone block, coal, furnace) crafted one Pocket Generator with every ingredient consumed, and the Item Collector's d/heh/fff grid (diamond, two hoppers, ender pearl, three ferricore ingots) crafted one Item Collector with every ingredient consumed")
    return 0


if __name__ == "__main__":
    sys.exit(main())
