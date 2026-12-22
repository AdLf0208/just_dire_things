#!/usr/bin/env python3
"""Parse the `/data get entity @s Inventory` reply for a broken machine's carried data.

The engine answers vanilla's line (keys sorted, one line):

    PlayerNNN has the following entity data: {components:
    {"minecraft:block_entity_data":{energy:1000000,feRemaining:1140,
    Items:[{Slot:0b,count:2,id:"minecraft:coal"}]}},count:1,
    id:"justdirethings:generatort1"}

This prints the shell assignments the e2e evaluates; it never fails, so an
absent component reads as `component=absent` and the e2e's own assertion gives
the verdict:

    component=present energy=1000000 fe=1140 fuel=minecraft:coal fuel_count=2

Usage: parse_drop.py "<data get reply>"
"""

import re
import sys

COMPONENT = "minecraft:block_entity_data"


def items_entries(text):
    """The `Items:[{...}]` list's (item id, count) entries, in slot order."""
    start = re.search(r"Items:\s*\[", text)
    if not start:
        return []
    index = start.end()
    depth = 1
    while index < len(text) and depth:
        if text[index] == "[":
            depth += 1
        elif text[index] == "]":
            depth -= 1
        index += 1
    entries = []
    for entry in re.findall(r"\{[^{}]*\}", text[start.end():index - 1]):
        count = re.search(r"count:\s*(-?\d+)", entry)
        item = re.search(r'id:\s*"([^"]+)"', entry)
        if count and item:
            entries.append((item.group(1), int(count.group(1))))
    return entries


def main(argv):
    if len(argv) != 2:
        print("usage: parse_drop.py '<data get reply>'", file=sys.stderr)
        return 2
    line = argv[1]
    present = COMPONENT in line
    energy = fe = None
    fuel, fuel_count = None, 0
    if present:
        after = line.split(COMPONENT, 1)[1]
        match = re.search(r"\benergy:\s*(-?\d+)", after)
        energy = int(match.group(1)) if match else None
        match = re.search(r"\bfeRemaining:\s*(-?\d+)", after)
        fe = int(match.group(1)) if match else None
        entries = items_entries(after)
        if entries:
            fuel, fuel_count = entries[0]
    print(f"component={'present' if present else 'absent'}")
    print(f"energy={energy if energy is not None else 'none'}")
    print(f"fe={fe if fe is not None else 'none'}")
    print(f"fuel={fuel or 'none'}")
    print(f"fuel_count={fuel_count}")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
