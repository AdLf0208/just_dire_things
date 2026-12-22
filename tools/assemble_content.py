#!/usr/bin/env python3
"""Assemble the content of Just Dire Things slice 1 (the Simple Coal Generator).

The flat SDK package **is** the mod (`horizon-mod.toml` + `src/` + `assets/` +
`data/`); this script rebuilds its `assets/` and `data/` from the pack jar
deterministically:

    python3 tools/assemble_content.py

Carried byte-for-byte from `justdirethings-1.5.7.jar`: the blockstate, the block
model, the item models of the generator and the four coals, the three block
textures and the four item textures.

Written (the 26.3 forms the carry pipeline would produce, by hand because the
jar is 1.21.1): the `items/` item definitions, the block/item declarations from
vanilla templates, the loot table, the recipe and its advancement, the creative
tab, the pickaxe tag and the `en_us` subset.

Every choice is recorded in CONTENT.md.
"""
import json
import zipfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
JAR = ROOT.parent / "_shared/licence-cache/justdirethings-1.5.7.jar"
CONTENT = ROOT
NS = "justdirethings"

CARRIED = [
    "assets/justdirethings/blockstates/generatort1.json",
    "assets/justdirethings/models/block/generatort1.json",
    "assets/justdirethings/models/item/generatort1.json",
    "assets/justdirethings/models/item/coal_t1.json",
    "assets/justdirethings/models/item/coal_t2.json",
    "assets/justdirethings/models/item/coal_t3.json",
    "assets/justdirethings/models/item/coal_t4.json",
    "assets/justdirethings/textures/block/generatort1_side.png",
    "assets/justdirethings/textures/block/generatort1_top.png",
    "assets/justdirethings/textures/block/generatort1_bottom.png",
    "assets/justdirethings/textures/item/coal_t1.png",
    "assets/justdirethings/textures/item/coal_t2.png",
    "assets/justdirethings/textures/item/coal_t3.png",
    "assets/justdirethings/textures/item/coal_t4.png",
    # Slice 3 (gap 10, coal blocks only): the four coal blocks and the charcoal
    # block, same carried shapes as the generator above.
    "assets/justdirethings/blockstates/coalblock_t1.json",
    "assets/justdirethings/blockstates/coalblock_t2.json",
    "assets/justdirethings/blockstates/coalblock_t3.json",
    "assets/justdirethings/blockstates/coalblock_t4.json",
    "assets/justdirethings/blockstates/charcoal.json",
    "assets/justdirethings/models/block/coalblock_t1.json",
    "assets/justdirethings/models/block/coalblock_t2.json",
    "assets/justdirethings/models/block/coalblock_t3.json",
    "assets/justdirethings/models/block/coalblock_t4.json",
    "assets/justdirethings/models/block/charcoal.json",
    "assets/justdirethings/models/item/coalblock_t1.json",
    "assets/justdirethings/models/item/coalblock_t2.json",
    "assets/justdirethings/models/item/coalblock_t3.json",
    "assets/justdirethings/models/item/coalblock_t4.json",
    "assets/justdirethings/models/item/charcoal.json",
    "assets/justdirethings/textures/block/coalblock_t1.png",
    "assets/justdirethings/textures/block/coalblock_t2.png",
    "assets/justdirethings/textures/block/coalblock_t3.png",
    "assets/justdirethings/textures/block/coalblock_t4.png",
    "assets/justdirethings/textures/block/charcoal.png",
    # Slice 4 (gap 13, the ferricore chain): the two item models and textures.
    "assets/justdirethings/models/item/ferricore_ingot.json",
    "assets/justdirethings/models/item/raw_ferricore.json",
    "assets/justdirethings/textures/item/ferricore_ingot.png",
    "assets/justdirethings/textures/item/raw_ferricore.png",
    # Slice 5 (gap 9's ferricore subset): the six tools' textures. Their models
    # are written below: the jar's model minus its code-side `overrides`.
    "assets/justdirethings/textures/item/ferricore_pickaxe.png",
    "assets/justdirethings/textures/item/ferricore_axe.png",
    "assets/justdirethings/textures/item/ferricore_shovel.png",
    "assets/justdirethings/textures/item/ferricore_hoe.png",
    "assets/justdirethings/textures/item/ferricore_sword.png",
    "assets/justdirethings/textures/item/bows/bow_ferricore.png",
    # Slice 6 (gap 9's ferricore armour): the four pieces' item textures. The
    # worn-layer textures are written to the 26.3 equipment paths below.
    "assets/justdirethings/textures/item/ferricore_helmet.png",
    "assets/justdirethings/textures/item/ferricore_chestplate.png",
    "assets/justdirethings/textures/item/ferricore_leggings.png",
    "assets/justdirethings/textures/item/ferricore_boots.png",
    # Slice 7 (the ferricore block family): the blockstate, the block and item
    # models and the block texture.
    "assets/justdirethings/blockstates/ferricore_block.json",
    "assets/justdirethings/models/block/ferricore_block.json",
    "assets/justdirethings/models/item/ferricore_block.json",
    "assets/justdirethings/textures/block/ferricore_block.png",
    # Slice 8 (the Simple Fuel Generator): the blockstate, the block and item
    # models and the three block textures.
    "assets/justdirethings/blockstates/generatorfluidt1.json",
    "assets/justdirethings/models/block/generatorfluidt1.json",
    "assets/justdirethings/models/item/generatorfluidt1.json",
    "assets/justdirethings/textures/block/generatorfluidt1_top.png",
    "assets/justdirethings/textures/block/generatorfluidt1_bottom.png",
    "assets/justdirethings/textures/block/generatorfluidt1_side.png",
    # Slice 9 (gap 3b, the fuel fluid): the still texture its look names. The
    # flowing and overlay sprites are client-code registrations this pin has no
    # data file for, so they are not carried.
    "assets/justdirethings/textures/block/fluid_source.png",
    "assets/justdirethings/textures/block/fluid_source.png.mcmeta",
    # Slice 11 (gap 4, the Energy Transmitter): the block and item models and
    # both block textures. The blockstate is not carried as the jar has it
    # (six `facing` variants): the content block API at this pin gives a block
    # no `facing` property, so main() writes the single "" variant.
    "assets/justdirethings/models/block/energytransmitter.json",
    "assets/justdirethings/models/item/energytransmitter.json",
    "assets/justdirethings/textures/block/energytransmitter.png",
    "assets/justdirethings/textures/block/energytransmitter_animation.png",
    "assets/justdirethings/textures/block/energytransmitter_animation.png.mcmeta",
    # Slice 19 (gap 4, the transmitter's machine slot): the battery item's
    # texture. Its model is written below: the jar's model minus its code-side
    # `overrides` (the `justdirethings:enabled` predicate).
    "assets/justdirethings/textures/item/pocket_generator.png",
    # Slice 25 (gap 6, the Item Collector): the block model, the item model and
    # the block texture. The blockstate is not carried as the jar has it (six
    # `facing` variants): the content block API gives a block no `facing`
    # property, so main() writes the single "" variant.
    "assets/justdirethings/models/block/itemcollector.json",
    "assets/justdirethings/models/item/itemcollector.json",
    "assets/justdirethings/textures/block/itemcollector.png",
    # Slice 26 (gap 6, the Simple Sensor): the block and item models and the
    # three animated block textures with their .mcmeta animation files. The
    # blockstate is written as the single "" variant for the same no-facing
    # reason as the collector's.
    "assets/justdirethings/models/block/sensort1.json",
    "assets/justdirethings/models/item/sensort1.json",
    "assets/justdirethings/textures/block/sensort1_side.png",
    "assets/justdirethings/textures/block/sensort1_side.png.mcmeta",
    "assets/justdirethings/textures/block/sensort1_top.png",
    "assets/justdirethings/textures/block/sensort1_top.png.mcmeta",
    "assets/justdirethings/textures/block/sensort1_bottom.png",
    "assets/justdirethings/textures/block/sensort1_bottom.png.mcmeta",
    # Slice 27 (gap 6, the Clicker): the block and item models and the three
    # block textures. The blockstate is written as the single "" variant for
    # the same no-facing reason as the collector's.
    "assets/justdirethings/models/block/clickert1.json",
    "assets/justdirethings/models/item/clickert1.json",
    "assets/justdirethings/textures/block/clickert1_top.png",
    "assets/justdirethings/textures/block/clickert1_bottom.png",
    "assets/justdirethings/textures/block/clickert1_side.png",
    # Slice 28 (gap 6, the Dropper): the block and item models and the three
    # block textures. The blockstate is written as the single "" variant for
    # the same no-facing reason as the collector's.
    "assets/justdirethings/models/block/droppert1.json",
    "assets/justdirethings/models/item/droppert1.json",
    "assets/justdirethings/textures/block/droppert1_top.png",
    "assets/justdirethings/textures/block/droppert1_bottom.png",
    "assets/justdirethings/textures/block/droppert1_side.png",
]

# 26.3 item definitions: a model, nothing else.


# NeoForge's data/neoforge/data_maps/item/furnace_fuels.json, now the item's own
# `minecraft:cooking_fuel` component (burn_time ticks, speed_multiplier).
COALS = {
    "coal_t1": (4800, 2.0),
    "coal_t2": (14400, 4.0),
    "coal_t3": (43200, 8.0),
    "coal_t4": (129600, 16.0),
}

LANG = {
    "itemGroup.justdirethings": "Just Dire Things",
    "block.justdirethings.generatort1": "Simple Coal Generator",
    "item.justdirethings.coal_t1": "Primal Coal",
    "item.justdirethings.coal_t2": "Blaze Ember",
    "item.justdirethings.coal_t3": "Voidflame Coal",
    "item.justdirethings.coal_t4": "Eclipse Ember",
    "block.justdirethings.coalblock_t1": "Primal Coal Block",
    "block.justdirethings.coalblock_t2": "Blaze Ember Block",
    "block.justdirethings.coalblock_t3": "Voidflame Coal Block",
    "block.justdirethings.coalblock_t4": "Eclipse Ember Block",
    "block.justdirethings.charcoal": "Charcoal Block",
    "item.justdirethings.ferricore_ingot": "Ferricore Ingot",
    "item.justdirethings.raw_ferricore": "Raw Ferricore",
    "item.justdirethings.ferricore_pickaxe": "Ferricore Pickaxe",
    "item.justdirethings.ferricore_axe": "Ferricore Axe",
    "item.justdirethings.ferricore_shovel": "Ferricore Shovel",
    "item.justdirethings.ferricore_hoe": "Ferricore Hoe",
    "item.justdirethings.ferricore_sword": "Ferricore Sword",
    "item.justdirethings.bow_ferricore": "Ferricore Bow",
    "item.justdirethings.ferricore_helmet": "Ferricore Helmet",
    "item.justdirethings.ferricore_chestplate": "Ferricore Chestplate",
    "item.justdirethings.ferricore_leggings": "Ferricore Leggings",
    "item.justdirethings.ferricore_boots": "Ferricore Boots",
    "block.justdirethings.ferricore_block": "Ferricore Block",
    "block.justdirethings.generatorfluidt1": "Simple Fuel Generator",
    "block.justdirethings.energytransmitter": "Energy Transmitter",
    # Slice 9: the world fluid and its bucket. The jar names the block
    # `<fluid>_block`; the pin's world fluid is the fluid's own id.
    "block.justdirethings.refined_t2_fluid": "Blaze Ember Fuel",
    "item.justdirethings.refined_t2_fluid_bucket": "Blaze Ember Fuel Bucket",
    # Slice 19 (gap 4): the battery the transmitter's machine slot drains.
    "item.justdirethings.pocket_generator": "Pocket Generator",
    # Slice 25 (gap 6): the Item Collector.
    "block.justdirethings.itemcollector": "Item Collector",
    # Slice 26 (gap 6): the Simple Sensor.
    "block.justdirethings.sensort1": "Simple Sensor",
    # Slice 27 (gap 6): the Clicker.
    "block.justdirethings.clickert1": "Simple Clicker",
    # Slice 28 (gap 6): the Dropper.
    "block.justdirethings.droppert1": "Simple Dropper",
}

# Slice 4 — the ferricore chain (gap 13). Upstream-declared acquisition only:
# `raw_ferricore_ore` drops 3-4 `raw_ferricore` (the ore block itself stays
# blocked(worldgen), gap 10's ore half), and the jar's two cooking recipes turn
# raw into ingot (`ferricore_ingot_smelted` 200t, `ferricore_ingot_blasted`
# 100t, both 1.0 xp). The items are plain vanilla-template items; no fuel
# component (the jar's furnace_fuels map has no ferricore entry).
FERRICORE_ITEMS = {
    "raw_ferricore": "minecraft:raw_iron",
    "ferricore_ingot": "minecraft:iron_ingot",
}

# Slice 3 — the coal blocks (gap 10's coal-block half; the ores stay blocked on
# worldgen). Burn times are the jar's `data_maps/item/furnace_fuels.json`
# (`coalblock_t1..t4` 48000/144000/432000/1296000, `charcoal` 16000); the speed
# multipliers are the block classes' `getBurnSpeedMultiplier()` at v1.5.7
# (CoalBlock_T1..T4: 2/4/8/16; CharcoalBlock has none, so the generator's
# fallback of 1). The block items carry them as `cooking_fuel` components on
# the block declaration, the shape other ports use for a block item's fuel.
COAL_BLOCKS = {
    "coalblock_t1": (48000, 2.0),
    "coalblock_t2": (144000, 4.0),
    "coalblock_t3": (432000, 8.0),
    "coalblock_t4": (1296000, 16.0),
    "charcoal": (16000, 1.0),
}

# The jar's loot table already has 26.3's singular condition.
LOOT = {
    "type": "minecraft:block",
    "pools": [
        {
            "bonus_rolls": 0.0,
            "conditions": [{"type": "minecraft:survives_explosion"}],
            "entries": [{"type": "minecraft:item", "name": f"{NS}:generatort1"}],
            "rolls": 1.0,
        }
    ],
    "random_sequence": f"{NS}:blocks/generatort1",
}

# The jar's shaped recipe, ingredients in 26.3's form. It did not match while
# `justdirethings:ferricore_ingot` was missing; slice 4 carries the ingot (and
# its raw->ingot cooking chain), so the recipe matches from 0.2.5.
RECIPE = {
    "type": "minecraft:crafting_shaped",
    "category": "misc",
    "group": "justdirethings",
    "key": {
        "c": "minecraft:coal",
        "f": "minecraft:blast_furnace",
        "i": f"{NS}:ferricore_ingot",
        "r": "minecraft:redstone",
    },
    "pattern": ["iri", "cfc", "iri"],
    "result": {"count": 1, "id": f"{NS}:generatort1"},
}


# Slice 5 (gap 9's ferricore subset) — the six base tools. GooTier.FERRICORE is
# (INCORRECT_FOR_IRON_TOOL, 500 uses, 7.0 speed, 2.5 attack-damage bonus, 15
# enchantment value, ferricore-ingot repair); each tool's constructor adds its
# own attack damage/speed argument to the tier bonus, and the bow has no tier
# (its own 250 durability). The per-tool abilities (oreminer, treefeller, ...)
# are code-side upgrades and are not part of this carry.
TOOL_TEMPLATES = {
    "ferricore_pickaxe": "minecraft:iron_pickaxe",
    "ferricore_axe": "minecraft:iron_axe",
    "ferricore_shovel": "minecraft:iron_shovel",
    "ferricore_hoe": "minecraft:iron_hoe",
    "ferricore_sword": "minecraft:iron_sword",
    "bow_ferricore": "minecraft:bow",
}
# (attack damage, attack speed) as 1.21.1's createAttributes computes them:
# the argument + the tier's 2.5 bonus for damage, the argument for speed.
TOOL_ATTRIBUTES = {
    "ferricore_pickaxe": (3.5, -2.8),
    "ferricore_axe": (9.5, -2.5),
    "ferricore_shovel": (4.0, -3.0),
    "ferricore_hoe": (0.5, -1.0),
    "ferricore_sword": (5.5, -2.0),
}
TOOL_MINEABLE = {
    "ferricore_pickaxe": "minecraft:mineable/pickaxe",
    "ferricore_axe": "minecraft:mineable/axe",
    "ferricore_shovel": "minecraft:mineable/shovel",
    "ferricore_hoe": "minecraft:mineable/hoe",
}
FERRICORE_USES = 500
FERRICORE_SPEED = 7.0
FERRICORE_ENCHANTMENT = 15
BOW_USES = 250

# The jar's c-tags, cut to the ids this package ships (a tag must not name an
# unshipped item), the same rule the pickaxe block tag follows.
TOOL_TAGS = {
    "bow": ["bow_ferricore"],
    "ranged_weapon": ["bow_ferricore"],
    "melee_weapon": ["ferricore_sword", "ferricore_axe"],
}

# Slice 6 (gap 9's ferricore armour) - the four pieces. ArmorTiers.FERRICORE is
# (armour points helmet 2 / chestplate 6 / leggings 5 / boots 2, enchantment 9,
# iron equip sound, toughness 0, knockback resistance 0, ferricore-ingot
# repair); the classes pass ArmorItem.Type.getDurability(15), so max_damage is
# helmet 165, chestplate 240, leggings 225, boots 195. Per piece:
# (vanilla template, equippable slot, armour points, max damage, modifier id).
ARMOUR = {
    "ferricore_helmet": ("minecraft:iron_helmet", "head", 2.0, 165, "minecraft:armor.helmet"),
    "ferricore_chestplate": ("minecraft:iron_chestplate", "chest", 6.0, 240, "minecraft:armor.chestplate"),
    "ferricore_leggings": ("minecraft:iron_leggings", "legs", 5.0, 225, "minecraft:armor.leggings"),
    "ferricore_boots": ("minecraft:iron_boots", "feet", 2.0, 195, "minecraft:armor.boots"),
}
FERRICORE_ARMOUR_ENCHANTMENT = 9

# The jar's armour tags, cut to the ids this package ships.
ARMOUR_TAGS = {
    "head_armor": ["ferricore_helmet"],
    "chest_armor": ["ferricore_chestplate"],
    "leg_armor": ["ferricore_leggings"],
    "foot_armor": ["ferricore_boots"],
}

# Slice 7 - the ferricore block family (gap 13's follow-up). Upstream's
# FerricoreBlock is a plain Block at strength 5.0/6.0 with
# requiresCorrectToolForDrops and metal sounds: vanilla's iron block template
# with its numbers raised. Its loot table drops the block itself; the jar's
# compression pair is `ferricore_ingot_9x9` (9 ingots -> block) and
# `ferricore_block_9x9` (block -> 9 ingots).
FERRICORE_BLOCK = "ferricore_block"


def write(rel, value):
    path = CONTENT / rel
    path.parent.mkdir(parents=True, exist_ok=True)
    if isinstance(value, (dict, list)):
        path.write_text(json.dumps(value, indent=2, sort_keys=False) + "\n")
    else:
        path.write_text(value)


def main():
    jar = zipfile.ZipFile(JAR)
    for name in CARRIED:
        data = jar.read(name)
        target = CONTENT / name
        target.parent.mkdir(parents=True, exist_ok=True)
        target.write_bytes(data)

    # 26.3 item definitions for the block item and the four fuels.
    for name in ("generatort1", *COALS):
        write(
            f"assets/{NS}/items/{name}.json",
            {"model": {"type": "minecraft:model", "model": f"{NS}:item/{name}"}},
        )
    write(f"assets/{NS}/lang/en_us.json", LANG)

    # The block: upstream's full-cube shape, strength 2.0, metal sounds, and a
    # block entity; vanilla's iron block has none of its own state properties and
    # the jar's blockstate has the single "" variant, so they match.
    write(
        f"data/{NS}/horizon/block/generatort1.json",
        {
            "template": "minecraft:iron_block",
            "properties": {
                "hardness": 2.0,
                "explosion_resistance": 2.0,
                "sounds": "minecraft:iron_block",
                "requires_tool": False,
            },
            "item": True,
        },
    )
    for name, (burn_time, speed) in COALS.items():
        write(
            f"data/{NS}/horizon/item/{name}.json",
            {
                "template": "minecraft:coal",
                "components": {
                    "minecraft:cooking_fuel": {
                        "burn_time": burn_time,
                        "speed_multiplier": speed,
                    }
                },
            },
        )

    write(f"data/{NS}/loot_table/blocks/generatort1.json", LOOT)
    write(f"data/{NS}/recipe/generatort1.json", RECIPE)

    # Slice 14 (gap 2): the generator's menu - its one fuel slot and the four
    # data slots upstream's `GeneratorT1BE.poweredMachineData` syncs (energy
    # low/high, burn remaining, max burn). The block opens it from the native
    # `ModContainer`'s menu, so the block declaration names no menu of its own.
    write(
        f"data/{NS}/horizon/menu/generator_t1.json",
        {"slots": 1, "data_slots": 4},
    )
    # Slice 15 (gap 2): the Simple Fuel Generator's menu - its one fuel slot and
    # the five data slots upstream syncs from `PoweredMachineContainerData`
    # (energy low/high) and `FluidContainerData` (fluid id, amount low/high).
    write(
        f"data/{NS}/horizon/menu/fuel_generator_t1.json",
        {"slots": 1, "data_slots": 5},
    )
    # Slice 16 (gap 4): the Energy Transmitter's menu - upstream's one machine
    # slot and the port's seven data slots: the six faces in Direction::ALL
    # order (down, up, north, south, west, east), then the redstone mode. The
    # faces are the port's own settings (upstream's GUI edits redstone, area and
    # filter instead and has no per-side editor); `/justdirethings side` edits
    # them and the menu shows them.
    # Slice 18 adds upstream's nine filter slots after the machine slot
    # (`FilterBasicHandler(9)`), so the menu is 10 container slots.
    write(
        f"data/{NS}/horizon/menu/energy_transmitter.json",
        {"slots": 10, "data_slots": 7},
    )

    # Slice 3: the coal blocks. Upstream's classes are strength 5.0/6.0 with
    # `requiresCorrectToolForDrops()`, which is vanilla's coal block exactly.
    for name in COAL_BLOCKS:
        write(
            f"assets/{NS}/items/{name}.json",
            {"model": {"type": "minecraft:model", "model": f"{NS}:item/{name}"}},
        )
    for name, (burn_time, speed) in COAL_BLOCKS.items():
        write(
            f"data/{NS}/horizon/block/{name}.json",
            {
                "template": "minecraft:coal_block",
                "properties": {
                    "hardness": 5.0,
                    "explosion_resistance": 6.0,
                    "sounds": "minecraft:coal_block",
                    "requires_tool": True,
                },
                "item": True,
                "components": {
                    "minecraft:cooking_fuel": {
                        "burn_time": burn_time,
                        "speed_multiplier": speed,
                    }
                },
            },
        )
        write(
            f"data/{NS}/loot_table/blocks/{name}.json",
            {
                "type": "minecraft:block",
                "pools": [
                    {
                        "bonus_rolls": 0.0,
                        "conditions": [{"type": "minecraft:survives_explosion"}],
                        "entries": [{"type": "minecraft:item", "name": f"{NS}:{name}"}],
                        "rolls": 1.0,
                    }
                ],
                "random_sequence": f"{NS}:blocks/{name}",
            },
        )
    # The jar's compression recipes (9 coal -> block) and unpack recipes
    # (block -> 9 coal), ingredients in 26.3's string form. Charcoal compresses
    # vanilla charcoal and unpacks back to it.
    for tier in range(1, 5):
        coal, block = f"coal_t{tier}", f"coalblock_t{tier}"
        write(
            f"data/{NS}/recipe/{coal}_9x9.json",
            {
                "type": "minecraft:crafting_shaped",
                "category": "building",
                "group": NS,
                "key": {"#": f"{NS}:{coal}"},
                "pattern": ["###", "###", "###"],
                "result": {"count": 1, "id": f"{NS}:{block}"},
            },
        )
        write(
            f"data/{NS}/recipe/{block}_9x9.json",
            {
                "type": "minecraft:crafting_shapeless",
                "category": "misc",
                "group": NS,
                "ingredients": [f"{NS}:{block}"],
                "result": {"count": 9, "id": f"{NS}:{coal}"},
            },
        )
    write(
        f"data/{NS}/recipe/charcoal_9x9.json",
        {
            "type": "minecraft:crafting_shaped",
            "category": "building",
            "group": NS,
            "key": {"#": "minecraft:charcoal"},
            "pattern": ["###", "###", "###"],
            "result": {"count": 1, "id": f"{NS}:charcoal"},
        },
    )
    write(
        f"data/{NS}/recipe/charcoal_block_9x9.json",
        {
            "type": "minecraft:crafting_shapeless",
            "category": "misc",
            "group": NS,
            "ingredients": [f"{NS}:charcoal"],
            "result": {"count": 9, "id": "minecraft:charcoal"},
        },
    )
    write(
        f"data/{NS}/horizon/creative_tab/machines.json",
        {
            "title": "Just Dire Things",
            "icon": f"{NS}:generatort1",
            "items": [
                f"{NS}:generatort1",
                *(f"{NS}:{name}" for name in COALS),
                *(f"{NS}:{name}" for name in COAL_BLOCKS),
            ],
        },
    )
    write(
        "data/minecraft/tags/block/mineable/pickaxe.json",
        {"values": [f"{NS}:generatort1", f"{NS}:generatorfluidt1", f"{NS}:energytransmitter", f"{NS}:itemcollector", f"{NS}:sensort1", f"{NS}:clickert1", f"{NS}:droppert1", *(f"{NS}:{name}" for name in COAL_BLOCKS), f"{NS}:{FERRICORE_BLOCK}"]},
    )

    # Slice 4: the ferricore items, their cooking recipes and the jar's tags.
    for name, template in FERRICORE_ITEMS.items():
        write(
            f"assets/{NS}/items/{name}.json",
            {"model": {"type": "minecraft:model", "model": f"{NS}:item/{name}"}},
        )
        write(f"data/{NS}/horizon/item/{name}.json", {"template": template})
    for recipe, rtype, ticks in (
        ("ferricore_ingot_smelted", "minecraft:smelting", 200),
        ("ferricore_ingot_blasted", "minecraft:blasting", 100),
    ):
        write(
            f"data/{NS}/recipe/{recipe}.json",
            {
                "type": rtype,
                "category": "misc",
                "cookingtime": ticks,
                "experience": 1.0,
                "ingredient": f"{NS}:raw_ferricore",
                "result": {"count": 1, "id": f"{NS}:ferricore_ingot"},
            },
        )
    # The jar's c-tags (data/c/tags/item/{ingots,raw_materials}/ferricore.json).
    write(
        "data/c/tags/item/ingots/ferricore.json",
        {"values": [f"{NS}:ferricore_ingot"]},
    )
    write(
        "data/c/tags/item/raw_materials/ferricore.json",
        {"values": [f"{NS}:raw_ferricore"]},
    )
    write(
        f"data/{NS}/horizon/creative_tab/machines.json",
        {
            "title": "Just Dire Things",
            "icon": f"{NS}:generatort1",
            "items": [
                f"{NS}:generatort1",
                *(f"{NS}:{name}" for name in COALS),
                *(f"{NS}:{name}" for name in COAL_BLOCKS),
                *(f"{NS}:{name}" for name in FERRICORE_ITEMS),
            ],
        },
    )
    # Slice 5: the ferricore tools (gap 9's ferricore subset). The jar's model
    # minus its `overrides` (the `justdirethings:enabled` / bow-pulling
    # predicates are code-side state this carry does not have), the 26.3 item
    # definition, the tool declaration with GooTier.FERRICORE applied as
    # components, and the jar's shaped recipe in 26.3's string form.
    for name, template in TOOL_TEMPLATES.items():
        model = json.loads(jar.read(f"assets/{NS}/models/item/{name}.json"))
        model.pop("overrides", None)
        write(f"assets/{NS}/models/item/{name}.json", model)
        write(
            f"assets/{NS}/items/{name}.json",
            {"model": {"type": "minecraft:model", "model": f"{NS}:item/{name}"}},
        )
        if name == "bow_ferricore":
            components = {"minecraft:max_damage": BOW_USES}
        else:
            damage, speed = TOOL_ATTRIBUTES[name]
            components = {
                "minecraft:attribute_modifiers": [
                    {
                        "amount": damage,
                        "id": "minecraft:base_attack_damage",
                        "operation": "add_value",
                        "slot": "mainhand",
                        "type": "minecraft:attack_damage",
                    },
                    {
                        "amount": speed,
                        "id": "minecraft:base_attack_speed",
                        "operation": "add_value",
                        "slot": "mainhand",
                        "type": "minecraft:attack_speed",
                    },
                ],
                "minecraft:enchantable": {"value": FERRICORE_ENCHANTMENT},
                "minecraft:max_damage": FERRICORE_USES,
                "minecraft:repairable": {"items": "#c:ingots/ferricore"},
            }
            if name in TOOL_MINEABLE:
                components["minecraft:tool"] = {
                    "rules": [
                        {
                            "blocks": "#minecraft:incorrect_for_iron_tool",
                            "correct_for_drops": False,
                        },
                        {
                            "blocks": f"#{TOOL_MINEABLE[name]}",
                            "correct_for_drops": True,
                            "speed": FERRICORE_SPEED,
                        },
                    ]
                }
        write(f"data/{NS}/horizon/item/{name}.json", {"template": template, "components": components})
        recipe = json.loads(jar.read(f"data/{NS}/recipe/{name}.json"))
        recipe["key"] = {key: value["item"] for key, value in recipe["key"].items()}
        write(f"data/{NS}/recipe/{name}.json", recipe)
    for tag, names in TOOL_TAGS.items():
        write(
            f"data/c/tags/item/tools/{tag}.json",
            {"values": [f"{NS}:{name}" for name in names]},
        )

    # Slice 6: the ferricore armour (gap 9's ferricore subset). The jar's model
    # minus its trim `overrides` (26.3 expresses trims as a select on
    # minecraft:trim_material; the trim overlay is a cosmetic family this slice
    # does not carry), the 26.3 item definition, the armour declaration with
    # ArmorTiers.FERRICORE applied as components, the jar's shaped recipe and
    # the armour tags. The worn layer is 26.3's equipment asset.
    for name, (template, slot, points, max_damage, modifier) in ARMOUR.items():
        model = json.loads(jar.read(f"assets/{NS}/models/item/{name}.json"))
        model.pop("overrides", None)
        write(f"assets/{NS}/models/item/{name}.json", model)
        write(
            f"assets/{NS}/items/{name}.json",
            {"model": {"type": "minecraft:model", "model": f"{NS}:item/{name}"}},
        )
        write(
            f"data/{NS}/horizon/item/{name}.json",
            {
                "template": template,
                "components": {
                    "minecraft:attribute_modifiers": [
                        {
                            "amount": points,
                            "id": modifier,
                            "operation": "add_value",
                            "slot": slot,
                            "type": "minecraft:armor",
                        }
                    ],
                    "minecraft:enchantable": {"value": FERRICORE_ARMOUR_ENCHANTMENT},
                    "minecraft:equippable": {
                        "asset_id": f"{NS}:ferricore",
                        "equip_sound": "minecraft:item.armor.equip_iron",
                        "slot": slot,
                    },
                    "minecraft:max_damage": max_damage,
                    "minecraft:repairable": {"items": "#c:ingots/ferricore"},
                },
            },
        )
        recipe = json.loads(jar.read(f"data/{NS}/recipe/{name}.json"))
        recipe["key"] = {key: value["item"] for key, value in recipe["key"].items()}
        write(f"data/{NS}/recipe/{name}.json", recipe)
    # 26.3 equipment asset: the worn layer, from the jar's 1.21.1 armour layers
    # (layer_1 is the humanoid set, layer_2 the leggings).
    write(
        f"assets/{NS}/equipment/ferricore.json",
        {
            "layers": {
                "humanoid": [{"texture": f"{NS}:ferricore"}],
                "humanoid_leggings": [{"texture": f"{NS}:ferricore"}],
            }
        },
    )
    for layer, target in (("layer_1", "humanoid"), ("layer_2", "humanoid_leggings")):
        path = CONTENT / f"assets/{NS}/textures/entity/equipment/{target}/ferricore.png"
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_bytes(jar.read(f"assets/{NS}/textures/models/armor/ferricore_{layer}.png"))
    for tag, names in ARMOUR_TAGS.items():
        values = [f"{NS}:{name}" for name in names]
        write(f"data/minecraft/tags/item/{tag}.json", {"values": values})
        write(f"data/minecraft/tags/item/enchantable/{tag}.json", {"values": values})
    # Slice 7: the ferricore block family. The jar's blockstate/model/texture
    # and both compression recipes; the declaration on vanilla's iron block with
    # upstream's raised strength and correct-tool requirement; the jar's own
    # loot table (it drops the block); and the 26.3 c: convention storage tag.
    write(
        f"assets/{NS}/items/{FERRICORE_BLOCK}.json",
        {"model": {"type": "minecraft:model", "model": f"{NS}:item/{FERRICORE_BLOCK}"}},
    )
    write(
        f"data/{NS}/horizon/block/{FERRICORE_BLOCK}.json",
        {
            "template": "minecraft:iron_block",
            "properties": {
                "hardness": 5.0,
                "explosion_resistance": 6.0,
                "sounds": "minecraft:iron_block",
                "requires_tool": True,
            },
            "item": True,
        },
    )
    write(
        f"data/{NS}/loot_table/blocks/{FERRICORE_BLOCK}.json",
        {
            "type": "minecraft:block",
            "pools": [
                {
                    "bonus_rolls": 0.0,
                    "conditions": [{"type": "minecraft:survives_explosion"}],
                    "entries": [{"type": "minecraft:item", "name": f"{NS}:{FERRICORE_BLOCK}"}],
                    "rolls": 1.0,
                }
            ],
            "random_sequence": f"{NS}:blocks/{FERRICORE_BLOCK}",
        },
    )
    for recipe in ("ferricore_ingot_9x9", "ferricore_block_9x9"):
        data = json.loads(jar.read(f"data/{NS}/recipe/{recipe}.json"))
        if "key" in data:
            data["key"] = {key: value["item"] for key, value in data["key"].items()}
        if "ingredients" in data:
            data["ingredients"] = [
                ingredient["item"] if isinstance(ingredient, dict) else ingredient
                for ingredient in data["ingredients"]
            ]
        write(f"data/{NS}/recipe/{recipe}.json", data)
    for kind in ("block", "item"):
        write(
            f"data/c/tags/{kind}/storage_blocks/ferricore.json",
            {"values": [f"{NS}:{FERRICORE_BLOCK}"]},
        )
    write(
        f"data/{NS}/horizon/creative_tab/machines.json",
        {
            "title": "Just Dire Things",
            "icon": f"{NS}:generatort1",
            "items": [
                f"{NS}:generatort1",
                f"{NS}:generatorfluidt1",
                *(f"{NS}:{name}" for name in COALS),
                *(f"{NS}:{name}" for name in COAL_BLOCKS),
                *(f"{NS}:{name}" for name in FERRICORE_ITEMS),
                *(f"{NS}:{name}" for name in TOOL_TEMPLATES),
                *(f"{NS}:{name}" for name in ARMOUR),
                f"{NS}:{FERRICORE_BLOCK}",
                f"{NS}:refined_t2_fluid_bucket",
                f"{NS}:energytransmitter",
                f"{NS}:pocket_generator",
                f"{NS}:itemcollector",
                f"{NS}:sensort1",
                f"{NS}:clickert1",
                f"{NS}:droppert1",
            ],
        },
    )
    # Slice 8 (gap 3): the Simple Fuel Generator. The block declaration is the
    # coal generator's (upstream's GeneratorFluidT1 is the same BaseMachineBlock
    # at strength 2.0, metal sounds, no correct-tool requirement); the item
    # model, blockstate and textures are the jar's; the loot table is the jar's,
    # its 1.21.1 `condition` spelling rewritten to 26.3's `type` (the slice-7
    # finding - the pin's condition reader dispatches on `type`).
    write(
        f"assets/{NS}/items/generatorfluidt1.json",
        {"model": {"type": "minecraft:model", "model": f"{NS}:item/generatorfluidt1"}},
    )
    write(
        f"data/{NS}/horizon/block/generatorfluidt1.json",
        {
            "template": "minecraft:iron_block",
            "properties": {
                "hardness": 2.0,
                "explosion_resistance": 2.0,
                "sounds": "minecraft:iron_block",
                "requires_tool": False,
            },
            "item": True,
        },
    )
    loot = json.loads(jar.read(f"data/{NS}/loot_table/blocks/generatorfluidt1.json"))
    for pool in loot.get("pools", []):
        pool["conditions"] = [
            {"type": c["condition"]} if "condition" in c else c
            for c in pool.get("conditions", [])
        ]
    write(f"data/{NS}/loot_table/blocks/generatorfluidt1.json", loot)
    # Slice 11 (gap 4): the Energy Transmitter. Its block is upstream's
    # BaseMachineBlock at strength 2.0 with metal sounds and no correct-tool
    # requirement, the generators' template; the jar's blockstate is reduced to
    # the single "" variant because the content block API at this pin gives a
    # block no `facing` property. The item model, block model and both textures
    # are carried; the loot table is the jar's, with the 1.21.1 `condition`
    # spelling rewritten to 26.3's `type`. The recipe (celestigem +
    # blazegold_ingot) is NOT carried: neither ingredient is ported, recorded in
    # notes.md as blocked.
    write(
        f"assets/{NS}/items/energytransmitter.json",
        {"model": {"type": "minecraft:model", "model": f"{NS}:item/energytransmitter"}},
    )
    write(
        f"assets/{NS}/blockstates/energytransmitter.json",
        {"variants": {"": {"model": f"{NS}:block/energytransmitter"}}},
    )
    write(
        f"data/{NS}/horizon/block/energytransmitter.json",
        {
            "template": "minecraft:iron_block",
            "properties": {
                "hardness": 2.0,
                "explosion_resistance": 2.0,
                "sounds": "minecraft:iron_block",
                "requires_tool": False,
            },
            "item": True,
        },
    )
    loot = json.loads(jar.read(f"data/{NS}/loot_table/blocks/energytransmitter.json"))
    for pool in loot.get("pools", []):
        pool["conditions"] = [
            {"type": c["condition"]} if "condition" in c else c
            for c in pool.get("conditions", [])
        ]
    write(f"data/{NS}/loot_table/blocks/energytransmitter.json", loot)
    # Slice 19 (gap 4): the Pocket Generator, the battery item the transmitter's
    # machine slot drains (upstream `drainFromSlot`). Upstream is a plain Item
    # with `stacksTo(1)` whose FE lives in the `justdirethings:forge_energy` int
    # component; the code half declares its item energy capability
    # (`ITEM_ENERGY`). The model is the jar's minus its code-side `overrides`
    # (the `justdirethings:enabled` predicate).
    # Top-up: the jar's crafting recipe is carried too, ingredients in 26.3's
    # string form - its grid is items this package already ships (ferricore
    # ingot, redstone block, coal, furnace) and tools/craft_check.py crafts it.
    pocket_model = json.loads(jar.read(f"assets/{NS}/models/item/pocket_generator.json"))
    pocket_model.pop("overrides", None)
    write(f"assets/{NS}/models/item/pocket_generator.json", pocket_model)
    write(
        f"assets/{NS}/items/pocket_generator.json",
        {"model": {"type": "minecraft:model", "model": f"{NS}:item/pocket_generator"}},
    )
    write(
        f"data/{NS}/horizon/item/pocket_generator.json",
        {
            "template": "minecraft:iron_ingot",
            "max_stack_size": 1,
        },
    )
    # Top-up: the jar's Pocket Generator recipe (iri/cfc/iri). The 1.21.1 key
    # values are {"item": id} objects; 26.3 takes the id string (the same
    # conversion every carried recipe above uses).
    pocket_recipe = json.loads(jar.read(f"data/{NS}/recipe/pocket_generator.json"))
    pocket_recipe["key"] = {key: value["item"] for key, value in pocket_recipe["key"].items()}
    write(f"data/{NS}/recipe/pocket_generator.json", pocket_recipe)
    # Slice 9 (gap 3b): the fuel fluid's look. The code declares it in the world
    # (Registrar::declare_world_fluid); this file says how it draws - upstream's
    # still sprite and its 0xFF8B0000 tint (ClientSetup's
    # IClientFluidTypeExtensions for refined T2). The flowing and overlay
    # sprites are client-code registrations with no data-file form at this pin.
    write(
        f"data/{NS}/horizon/fluid/refined_t2_fluid.json",
        {
            "sprite": f"{NS}:block/fluid_source",
            "tint": 0xFF8B0000,
        },
    )
    # Slice 25 (gap 6): the Item Collector. The block declaration is the
    # machines' iron-block template at upstream's strength 2.0 with noOcclusion;
    # the blockstate is the single "" variant (no `facing` property at this
    # pin); the loot table is the jar's with the 1.21.1 `condition` spelling
    # rewritten to 26.3's `type`; the recipe is the jar's in 26.3's string form.
    # The jar's advancement and its nbt-clear recipe are not carried (a
    # cosmetic unlock and a data-clearing duplicate; CONTENT.md).
    write(
        f"assets/{NS}/items/itemcollector.json",
        {"model": {"type": "minecraft:model", "model": f"{NS}:item/itemcollector"}},
    )
    write(
        f"assets/{NS}/blockstates/itemcollector.json",
        {"variants": {"": {"model": f"{NS}:block/itemcollector"}}},
    )
    write(
        f"data/{NS}/horizon/block/itemcollector.json",
        {
            "template": "minecraft:iron_block",
            "properties": {
                "hardness": 2.0,
                "explosion_resistance": 2.0,
                "sounds": "minecraft:iron_block",
                "requires_tool": False,
                "occludes": False,
            },
            "item": True,
        },
    )
    loot = json.loads(jar.read(f"data/{NS}/loot_table/blocks/itemcollector.json"))
    for pool in loot.get("pools", []):
        pool["conditions"] = [
            {"type": c["condition"]} if "condition" in c else c
            for c in pool.get("conditions", [])
        ]
    write(f"data/{NS}/loot_table/blocks/itemcollector.json", loot)
    collector_recipe = json.loads(jar.read(f"data/{NS}/recipe/itemcollector.json"))
    collector_recipe["key"] = {
        key: value["item"] for key, value in collector_recipe["key"].items()
    }
    write(f"data/{NS}/recipe/itemcollector.json", collector_recipe)
    # Slice 26 (gap 6): the Simple Sensor. The machines' iron-block template at
    # upstream's strength 2.0 (SensorT1 is a BaseMachineBlock with metal sounds
    # and no correct-tool requirement); the blockstate is the single "" variant
    # (no `facing` property at this pin); the loot table is the jar's with the
    # 1.21.1 `condition` spelling rewritten to 26.3's `type`; the recipe is the
    # jar's in 26.3's string form. The jar's advancement and its nbt-clear
    # recipe are not carried (a cosmetic unlock and a data-clearing duplicate;
    # CONTENT.md).
    write(
        f"assets/{NS}/items/sensort1.json",
        {"model": {"type": "minecraft:model", "model": f"{NS}:item/sensort1"}},
    )
    write(
        f"assets/{NS}/blockstates/sensort1.json",
        {"variants": {"": {"model": f"{NS}:block/sensort1"}}},
    )
    write(
        f"data/{NS}/horizon/block/sensort1.json",
        {
            "template": "minecraft:iron_block",
            "properties": {
                "hardness": 2.0,
                "explosion_resistance": 2.0,
                "sounds": "minecraft:iron_block",
                "requires_tool": False,
            },
            "item": True,
        },
    )
    loot = json.loads(jar.read(f"data/{NS}/loot_table/blocks/sensort1.json"))
    for pool in loot.get("pools", []):
        pool["conditions"] = [
            {"type": c["condition"]} if "condition" in c else c
            for c in pool.get("conditions", [])
        ]
    write(f"data/{NS}/loot_table/blocks/sensort1.json", loot)
    sensor_recipe = json.loads(jar.read(f"data/{NS}/recipe/sensort1.json"))
    sensor_recipe["key"] = {
        key: value["item"] for key, value in sensor_recipe["key"].items()
    }
    write(f"data/{NS}/recipe/sensort1.json", sensor_recipe)
    # Slice 27 (gap 6): the Clicker. The machines' iron-block template at
    # upstream's strength 2.0 (ClickerT1 is a BaseMachineBlock with metal
    # sounds and no correct-tool requirement); the blockstate is the single ""
    # variant (no `facing` property at this pin); the loot table is the jar's
    # with the 1.21.1 `condition` spelling rewritten to 26.3's `type`; the
    # recipe is the jar's in 26.3's string form. The jar's advancement and its
    # nbt-clear recipe are not carried (a cosmetic unlock and a data-clearing
    # duplicate; CONTENT.md).
    write(
        f"assets/{NS}/items/clickert1.json",
        {"model": {"type": "minecraft:model", "model": f"{NS}:item/clickert1"}},
    )
    write(
        f"assets/{NS}/blockstates/clickert1.json",
        {"variants": {"": {"model": f"{NS}:block/clickert1"}}},
    )
    write(
        f"data/{NS}/horizon/block/clickert1.json",
        {
            "template": "minecraft:iron_block",
            "properties": {
                "hardness": 2.0,
                "explosion_resistance": 2.0,
                "sounds": "minecraft:iron_block",
                "requires_tool": False,
            },
            "item": True,
        },
    )
    loot = json.loads(jar.read(f"data/{NS}/loot_table/blocks/clickert1.json"))
    for pool in loot.get("pools", []):
        pool["conditions"] = [
            {"type": c["condition"]} if "condition" in c else c
            for c in pool.get("conditions", [])
        ]
    write(f"data/{NS}/loot_table/blocks/clickert1.json", loot)
    clicker_recipe = json.loads(jar.read(f"data/{NS}/recipe/clickert1.json"))
    clicker_recipe["key"] = {
        key: value["item"] for key, value in clicker_recipe["key"].items()
    }
    write(f"data/{NS}/recipe/clickert1.json", clicker_recipe)
    # Slice 28 (gap 6): the Dropper. The machines' iron-block template at
    # upstream's strength 2.0 (DropperT1 is a BaseMachineBlock with metal
    # sounds and no correct-tool requirement); the blockstate is the single ""
    # variant (no `facing` property at this pin); the loot table is the jar's
    # with the 1.21.1 `condition` spelling rewritten to 26.3's `type`; the
    # recipe is the jar's in 26.3's string form. The jar's advancement and its
    # nbt-clear recipe are not carried (a cosmetic unlock and a data-clearing
    # duplicate; CONTENT.md).
    write(
        f"assets/{NS}/items/droppert1.json",
        {"model": {"type": "minecraft:model", "model": f"{NS}:item/droppert1"}},
    )
    write(
        f"assets/{NS}/blockstates/droppert1.json",
        {"variants": {"": {"model": f"{NS}:block/droppert1"}}},
    )
    write(
        f"data/{NS}/horizon/block/droppert1.json",
        {
            "template": "minecraft:iron_block",
            "properties": {
                "hardness": 2.0,
                "explosion_resistance": 2.0,
                "sounds": "minecraft:iron_block",
                "requires_tool": False,
            },
            "item": True,
        },
    )
    loot = json.loads(jar.read(f"data/{NS}/loot_table/blocks/droppert1.json"))
    for pool in loot.get("pools", []):
        pool["conditions"] = [
            {"type": c["condition"]} if "condition" in c else c
            for c in pool.get("conditions", [])
        ]
    write(f"data/{NS}/loot_table/blocks/droppert1.json", loot)
    dropper_recipe = json.loads(jar.read(f"data/{NS}/recipe/droppert1.json"))
    dropper_recipe["key"] = {
        key: value["item"] for key, value in dropper_recipe["key"].items()
    }
    write(f"data/{NS}/recipe/droppert1.json", dropper_recipe)
    files = sorted(
        p.relative_to(CONTENT)
        for part in ("assets", "data")
        for p in (CONTENT / part).rglob("*")
        if p.is_file()
    )
    print(f"{len(files)} files:")
    for name in files:
        print(f"  {name}")


if __name__ == "__main__":
    main()
