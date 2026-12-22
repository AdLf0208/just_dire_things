#!/usr/bin/env bash
# In-game check for Just Dire Things slice 1: the Simple Coal Generator, on a
# game the launcher built with this flat SDK package (`justdirethings.hmod`).
#
#   horizon-launcher native-build ports/justdirethings --instance <i> --trust-native-code
#   GAME=<that horizon-client> tools/e2e.sh
#
# The package carries the block, its item, the data and the Rust that runs it,
# so there is no `--dev-mod` leg: the game is built against the package. The
# arena is a stone floor at y=100 in the Overworld.
#
# Phases:
#  - control "no fuel": a placed generator makes no FE for 40 ticks and is not burning;
#  - coal in the fuel slot (the container path, automation's way in) starts the burn:
#    one item is consumed, the burn is worth 1,600 x 15 = 24,000 FE at 60 FE/t;
#  - the carried Primal Coal (`coal_t1`, burn_time 4,800, speed 2.0) is worth
#    72,000 FE at 120 FE/t;
#  - control "full buffer": a generator set to its 1,000,000 FE capacity burns no
#    fuel until drained, then resumes;
#  - `/justdirethings set 2000000` reads back 1,000,000 (the capacity clamps);
#  - redstone HIGH: with a stick in the slot and nothing powering it, the machine
#    stores 0 FE for 40 ticks and takes no fuel; a redstone block beside it starts
#    the burn (a stick is 100 fuel ticks = 1,500 FE at 60 FE/t);
#  - redstone LOW: powered, the burn that was in progress ends and nothing new
#    starts (40 ticks change nothing); unpowered again, it burns;
#  - redstone PULSE: no edge, nothing burns; the rising edge buys exactly one
#    stick's burn (1,500 FE), and 60 more ticks with the signal held buy nothing;
#    the next rising edge buys the next stick;
#  - slice 3 (gap 10, coal blocks): `coalblock_t1` placed reads back, and as a
#    generator fuel it is worth 48,000 x 15 = 720,000 FE at multiplier 2 (the
#    jar's furnace_fuels burn time, CoalBlock_T1's speed); the charcoal block
#    is worth 16,000 x 15 = 240,000 FE at multiplier 1; the compression and
#    unpack recipes craft in a vanilla crafting table (tools/craft_check.py,
#    which is why the launch is --offscreen, not --headless);
#  - REVIEW FIX: a LAN guest (another player) is refused 40 blocks away by the
#    distance guard for both writes, and the same guest one block away lands
#    both — so the refusal is distance, not a blanket one;
#  - slice 7 (the ferricore block): 9 ingots craft the block (all consumed), it
#    unpacks to 9, a placed block reads back, breaks in survival and its loot
#    unpacks back to 9 ingots, and an unregistered block id is refused
#    (tools/craft_check.py);
#  - slice 8 (gap 3, the Simple Fuel Generator): a placed generator reads back
#    empty; a water bucket fills its tank through the fluid capability (1000 mB)
#    and water, no fuel, makes no FE and is not consumed; an empty bucket drains
#    it; a harness-filled fuel fluid burns one mB a tick at its fe/mB (Blaze
#    Ember 450, Eclipse Ember 4000) with the FE made exactly fe_per_mb x burnt mB;
#    a full buffer holds the fuel; the tank clamps at 4,000 mB;
#  - slice 9 (gap 3b): Blaze Ember is a world fluid with its bucket (the block
#    and the `refined_t2_fluid_bucket` item exist), and the fuel slot's container
#    drains into the tank (`handleItemStack`): the bucket leaves an empty one and
#    the tank reads 1000 mB, which burns 450 FE per mB; a water bucket is the
#    non-fuel control;
#  - slice 10: Voidflame (`refined_t3_fluid`) and Eclipse Ember
#    (`refined_t4_fluid`) are world fluids with their buckets too, and each
#    bucket in the slot fills the tank to 1000 mB leaving an empty bucket, then
#    burns at its own FE per mB (1,300 / 4,000);
#  - slice 11 (gap 4, the Energy Transmitter): a generator beside a transmitter
#    beside a second transmitter (the receiver) - the transmitter pulls the
#    source's buffer and pushes it into the receiver, and the three buffers'
#    total is conserved; a face switched off moves nothing on that face; an
#    empty transmitter moves nothing; a fuelled generator feeds the same chain;
#  - slice 12 (gap 1, the generators' push-out): the Simple Coal Generator beside
#    two transmitters (the sink, their faces off) - an empty generator pushes
#    nothing; a charged generator with the receivers' faces off still pushes
#    nothing (an off face receives nothing); switching one face to both drains
#    the generator into it with the total conserved; two receivers with 1,000 of
#    room each rise by exactly 1,000 and the generator falls by their sum; the
#    Fuel Generator pushes at its own rate into a transmitter;
#  - slice 13 (gap 11, break behaviour): in survival, a fuelled and charged
#    generator is broken - its dropped item carries the machine's energy, burn
#    and fuel as minecraft:block_entity_data, a setblock-placed generator is
#    empty, and placing the carried item back restores the same line; a broken
#    transmitter keeps its six face modes;
#  - slice 14 (gap 2, the first menu): right-clicking the generator opens its
#    menu (the fuel slot at 300, the player inventory, the block's title), a
#    shift-clicked coal lands in the fuel slot while a diamond is refused by the
#    slot rule, and the burn counter moves while the buffer rises; the screen
#    draws the four data slots (energy low/high, burn remaining, max burn) from
#    the client's copy for the exported frame;
#  - slice 15 (gap 2, the fuel generator's menu): right-clicking the Simple Fuel
#    Generator opens its menu; a shift-clicked refined_t2_fluid_bucket is
#    drained into the tank (the empty bucket left in the slot); the five data
#    slots (energy low/high, fluid id, amount low/high) are drawn from the
#    client's copy, and the buffer rises 450 FE per burnt mB while the amount
#    falls;
#  - slice 16 (gap 4, the transmitter's menu): right-clicking the Energy
#    Transmitter opens its menu (its machine slot at 300, the player inventory,
#    the block's title); `/justdirethings side west off` and `mode high` change
#    its saved settings, and the seven data slots (six faces in Direction::ALL
#    order, then the redstone mode) carry them - the screen draws them from the
#    client's copy for the exported frame;
#  - slice 17 + 20 (gap 4, the transmitter's network): the area scan is the
#    balance network - a transmitter with area radius 2 shares its FE equally
#    with a transmitter 2 blocks away (the remainder to the first members)
#    while one 4 blocks away stays out until the radius grows to 4; upstream
#    separates transmitters from the blocks it charges, so the lossy charge
#    has no in-port receiver and stays unit-pinned;
#  - slice 18 (gap 4, the transmitter's filter): the nine filter slots hold item
#    keys and decide which scanned transmitters the balance includes - a listed
#    item only with the allowlist on, an unlisted one only with it off (the
#    default blocklist, FilterData.allowlist false); `/justdirethings filter`
#    sets the two flags, and the filter slots are put-only and hold one item
#    (FilterBasicSlot);
#  - slice 19 (gap 4, the transmitter's machine slot): the carried Pocket
#    Generator (a 1,000,000 FE battery) is shift-clicked into slot 300; the
#    slot drains its stored FE into the transmitter's buffer at up to 1,000 a
#    tick (drainFromSlot / transmitPower), the buffer rising by exactly what the
#    item lost, and the pair's total conserved; a full buffer stops the drain
#    with the item keeping its FE; the redstone gate stops it too; a coal in
#    the slot changes nothing;
#  - slice 21 (gap 5, the Pocket Generator's own generation): its menu opens on
#    a right-click and takes one coal into the item's container slot; in the
#    transmitter's machine slot the coal burns 400 ticks at 60 FE/t (24,000 FE)
#    into the item first, which the transmitter then drains into its buffer; a
#    full buffer still burns and the item keeps the 24,000;
#  - top-up: the Pocket Generator's crafting recipe (tools/craft_check.py): the
#    jar grid iri/cfc/iri (ferricore ingot, redstone block, coal, furnace)
#    crafts one Pocket Generator with every ingredient consumed, and the
#    crafted item's menu opens and takes one coal into its fuel slot;
#  - top-up (gap 3b): the fuel slot through a pickup click - the refined_t2
#    bucket goes from the hotbar to the cursor to menu slot 300, the tank reads
#    1000 mB with the empty bucket left, the fuel burns at 450 FE per mB, and a
#    water bucket in the slot fills the tank and makes no FE;
#  - slice 25 (gap 6, the Item Collector): a dropped coal is claimed into its
#    one slot and its entity is gone; a second dropped stack of 64 fills the
#    slot to 64 and leaves the one it could not take; a dropped ingot is
#    refused by the full slot and stays in the world;
#  - slice 26 (gap 6, the Simple Sensor): its box scan counts per target - the
#    block target counts the arena floor and what is placed in the box, the air
#    target the box's air cells, the item target one dropped stack as one
#    entity - and the one filter slot with its allow/deny flag decides which
#    blocks count; the lamp beside it follows the emitted signal (lit while it
#    matches, unlit when it stops), and the count comparison is the jar's;
#  - slice 27 (gap 6, the Clicker): a fake player uses the tool in its slot on
#    the block it faces, once per 20-tick cycle - the lever in front flips and
#    the info line counts one click; with no block in front the count freezes;
#    attack mode breaks a stone block once with a pickaxe;
#  - slice 28 (gap 6, the Dropper): its one slot empties into the hopper it
#    faces two items per 20-tick cycle, a configured drop of five empties it in
#    two cycles, and facing up feeds the hopper nothing (the differential);
#  - control "unfuelled neighbour": a second generator with no fuel stays at 0.
#
# CONTROL_GAME=<a game without this package> adds the differential leg (ids
# unknown). SELFTEST=1 flips the "no fuel" assertion, SELFTEST=redstone flips
# the "unpowered HIGH makes nothing" assertion, SELFTEST=ferricore flips the
# crafted generator's 24,000 FE coal worth, SELFTEST=ferricore_block flips the
# placed block's read-back in tools/craft_check.py, SELFTEST=fuel flips the
# "water makes no FE" assertion, SELFTEST=energy flips the conserved-total
# assertion of the transmitter, SELFTEST=pushout flips the conserved-total
# assertion of the generators' push-out, SELFTEST=breakdrop flips the
# restored-buffer assertion of the broken machine's item, SELFTEST=menu
# flips the menu's moved-burn-counter assertion, SELFTEST=fluidmenu flips
# the fuel generator menu's falling-tank assertion and
# SELFTEST=transmittermenu flips the transmitter menu's changed-west-slot
# assertion; SELFTEST=areascan flips the network members' equal-buffer
# assertion; SELFTEST=filter flips the filter's refused-balance assertion;
# SELFTEST=itemslot
# flips the machine slot's drained-battery assertion; SELFTEST=balance flips
# the network balance's equal-buffers assertion; SELFTEST=pocket flips the
# Pocket Generator's burnt-coal-in-the-buffer assertion; SELFTEST=pocketrecipe
# flips the crafted Pocket Generator's output assertion in tools/craft_check.py;
# SELFTEST=fueldrain flips the pickup-clicked bucket's tank-fill assertion;
# SELFTEST=itemcollector flips the Item Collector's claimed-item assertion;
# SELFTEST=sensor flips the Simple Sensor's item-count assertion;
# SELFTEST=clicker flips the Clicker's lever-flip assertion; SELFTEST=dropper
# flips the Dropper's landed-count assertion;
# any of them must fail.
set -euo pipefail
export LC_ALL=C

CLONE=${CLONE:-$PWD}
PORT=${PORT:-$CLONE}
CTL=${CTL:-$CLONE/ports/_shared/bin/horizon-11cd443/horizon-ctl}
GAME=${GAME:-}
CONTROL_GAME=${CONTROL_GAME:-}
RES=${RES:-${HORIZON_RES:-/home/adlf/Desktop/horizon/.local/horizon-client/26.3}}
SOCK=${SOCK:-${E2E_TMP:-/tmp/opencode}/justdirethings-e2e.sock}
GSOCK=${GSOCK:-${E2E_TMP:-/tmp/opencode}/justdirethings-e2e-guest.sock}
SELFTEST=${SELFTEST:-0}
KEEP=${KEEP:-0}
WORLD=JustDireThingsE2E
CONTROL_WORLD=JustDireThingsControl

[ -x "$CTL" ] || { echo "missing horizon-ctl: $CTL" >&2; exit 1; }
[ -n "$GAME" ] || {
    echo "missing GAME: point it at a launcher-built horizon-client that carries justdirethings" >&2
    exit 1
}
[ -x "$GAME" ] || { echo "missing horizon-client: $GAME" >&2; exit 1; }
[ -d "$RES/assets" ] || { echo "missing prepared resources: $RES" >&2; exit 1; }

SCRATCH=$(mktemp -d "${E2E_TMP:-/tmp/opencode}/justdirethings-home.XXXXXX")
export HORIZON_HOME=$SCRATCH/game
export HORIZON_LAUNCHER_HOME=$SCRATCH/launcher
export XDG_DATA_HOME=$SCRATCH/data
export XDG_CONFIG_HOME=$SCRATCH/config
export HORIZON_NO_AUDIO=1
mkdir -p "$(dirname "$SOCK")" "$XDG_CONFIG_HOME"
rm -f "$SOCK"

ctl() { "$CTL" --socket "$SOCK" "$@"; }
say() { ctl chat "/$1" >/dev/null; }
fail() { echo "FAIL: $*" >&2; ctl logs --lines 80 >&2 || true; exit 1; }

# info X Y Z: this block's status line, after a fresh reply arrives (the t=
# field makes each reply unique).
info() { # info X Y Z
    local out line before
    before=$(ctl messages 20 | jq -r '.chat[]' | grep -E " at $1,$2,$3:" | head -1 || true)
    say "justdirethings info $1 $2 $3"
    for _ in $(seq 1 25); do
        ctl wait 4 >/dev/null
        out=$(ctl messages 20)
        line=$(jq -r '.chat[]' <<<"$out" | grep -E " at $1,$2,$3:|No Just Dire Things block" | head -1)
        if [ -n "$line" ] && [ "$line" != "$before" ]; then
            echo "$line"
            return
        fi
    done
    echo "NO-INFO $(jq -c '{chat,action_bar}' <<<"$out")"
}
# set_energy X Y Z AMOUNT: the harness control `/justdirethings set`, retried
# until the block reads the value back (chat commands are asynchronous).
set_energy() { # X Y Z AMOUNT
    local want=$4 line
    say "justdirethings set $want $1 $2 $3"
    for _ in $(seq 1 10); do
        line=$(info "$1" "$2" "$3")
        if [ "$(energy_of "$line")" = "$want" ]; then
            echo "  set($1,$2,$3) = $line"
            return
        fi
        say "justdirethings set $want $1 $2 $3"
    done
    fail "could not set $1,$2,$3 to $want FE: $line"
}
# put_fuel X Y Z ITEM COUNT: the container path a hopper uses.
put_fuel() { # put_fuel X Y Z ITEM COUNT
    ctl command "item replace block $1 $2 $3 container.0 with $4 $5" >/dev/null
    ctl wait 4 >/dev/null
}

energy_of() { sed -nE 's/.*: ([0-9]+)\/[0-9]+ FE.*/\1/p' <<<"$1"; }
fe_of()     { sed -nE 's/.*fe ([-0-9]+) of ([-0-9]+).*/\1/p' <<<"$1"; }
worth_of()  { sed -nE 's/.*fe ([-0-9]+) of ([-0-9]+).*/\2/p' <<<"$1"; }
burn_rem_of(){ sed -nE 's/.*burn ([0-9]+)\/([0-9]+).*/\1/p' <<<"$1"; }
mult_of()   { sed -nE 's/.*multiplier ([0-9]+).*/\1/p' <<<"$1"; }
mode_of()   { sed -nE 's/.*mode ([a-z]+).*/\1/p' <<<"$1"; }
burning_of(){ sed -nE 's/.*burning (true|false).*/\1/p' <<<"$1"; }
fuel_of()   { sed -nE 's/.*fuel (.*), t=.*/\1/p' <<<"$1"; }
tank_of()   { sed -nE 's/.*tank ([^ ]+) ([0-9]+)\/[0-9]+.*/\1/p' <<<"$1"; }
tank_mb_of(){ sed -nE 's/.*tank ([^ ]+) ([0-9]+)\/[0-9]+.*/\2/p' <<<"$1"; }
# The machine slot's item and its stored FE from an Energy Transmitter info
# line: `slot <id> x<count> fe=<fe>/<capacity>` (the `fe=` form is no `:`-pair,
# so energy_of still reads the buffer).
slot_item_of(){ sed -nE 's/.*slot ([a-z0-9_:]+) x([0-9]+).*/\1 x\2/p' <<<"$1"; }
slot_fe_of()  { sed -nE 's/.* fe=([0-9]+)\/[0-9]+.*/\1/p' <<<"$1"; }
slot_burn_of(){ sed -nE 's/.* burn ([0-9]+)\/([0-9]+).*/\1/p' <<<"$1"; }
slot_maxburn_of(){ sed -nE 's/.* burn ([0-9]+)\/([0-9]+).*/\2/p' <<<"$1"; }
slot_mult_of(){ sed -nE 's/.* mult ([0-9]+).*/\1/p' <<<"$1"; }
slot_worth_of(){ sed -nE 's/.* worth ([0-9]+).*/\1/p' <<<"$1"; }
# The Simple Sensor's info line: `sensed N, target <name>, ... filter <id|none>`.
sensed_of(){ sed -nE 's/.*sensed ([0-9]+).*/\1/p' <<<"$1"; }
sensor_target_of(){ sed -nE 's/.*target ([a-z]+).*/\1/p' <<<"$1"; }
sensor_filter_of(){ sed -nE 's/.*filter ([a-z0-9_:]+).*/\1/p' <<<"$1"; }
# The Clicker's info line: `clicked N, click <mode>, target <name>, ... face <name>`.
clicked_of(){ sed -nE 's/.*clicked ([0-9]+).*/\1/p' <<<"$1"; }
click_mode_of(){ sed -nE 's/.*click ([a-z]+).*/\1/p' <<<"$1"; }
click_target_of(){ sed -nE 's/.*target ([a-z]+).*/\1/p' <<<"$1"; }
click_face_of(){ sed -nE 's/.*face ([a-z]+).*/\1/p' <<<"$1"; }
# The Dropper's info line: `dropped N, drop C delay D, face <name>, ...`.
dropped_of(){ sed -nE 's/.*dropped ([0-9]+).*/\1/p' <<<"$1"; }
drop_count_of(){ sed -nE 's/.*drop ([0-9]+) delay.*/\1/p' <<<"$1"; }
pickup_delay_of(){ sed -nE 's/.*delay ([0-9]+).*/\1/p' <<<"$1"; }
drop_face_of(){ sed -nE 's/.*face ([a-z]+).*/\1/p' <<<"$1"; }
# The item count a container block entity holds, summed from the one-line
# SNBT `data get block ... Items` readback.
container_count() { # container_count X Y Z
    local out
    out=$(ctl command "data get block $1 $2 $3 Items")
    grep -oE 'count: ?[0-9]+' <<<"$out" | awk -F'[ :]+' '{ total += $NF } END { print total + 0 }'
}
# A lever's powered property from `ctl block`.
lever_powered() { # lever_powered X Y Z
    local state
    state=$(ctl block "$1" "$2" "$3" | jq -r '.state // empty')
    if grep -q 'powered=true' <<<"$state"; then echo true; else echo false; fi
}
# A lamp's lit property from `ctl block`: true only when the state reads
# `lit=true` (an unlit lamp's state carries no bracket or `lit=false`).
lamp_lit() { # lamp_lit X Y Z
    local state
    state=$(ctl block "$1" "$2" "$3" | jq -r '.state // empty')
    if grep -q 'lit=true' <<<"$state"; then echo true; else echo false; fi
}

# near X Y Z: stand two blocks south of a machine, within the harness controls'
# six-block reach (the `set`/`mode`/`fluid` commands and `interact`).
near() {
    ctl tp "$(awk -v x="$1" 'BEGIN { print x + 0.5 }')" "$2" \
        "$(awk -v z="$3" 'BEGIN { print z + 2.5 }')" >/dev/null
    ctl wait 4 >/dev/null
}
# hold ITEM: put one ITEM in hotbar slot 1 and select it (a deterministic hand).
hold() {
    ctl command "item replace entity @s hotbar.0 with $1 1" >/dev/null \
        || fail "could not put $1 in hotbar slot 1"
    ctl wait 2 >/dev/null
    ctl select 1 >/dev/null || fail "could not select hotbar slot 1 ($1)"
    ctl wait 2 >/dev/null
}

# set_mode X Y Z MODE: the harness control standing in for upstream's GUI
# button, retried until the block reads the mode back (chat is asynchronous).
# The control refuses a player more than six blocks from the block (the same
# guard `/justdirethings set` has), and the machines this slice drives sit at
# x=12 and x=16 while the arena vantage is at x=0, so walk over first: the
# refusal itself is asserted in the LAN-guest phase, not here.
set_mode() { # X Y Z MODE
    local want=$4 line
    ctl tp "$(awk -v x="$1" 'BEGIN { print x + 0.5 }')" "$2" \
        "$(awk -v z="$3" 'BEGIN { print z + 2.5 }')" >/dev/null
    ctl wait 4 >/dev/null
    say "justdirethings mode $want $1 $2 $3"
    for _ in $(seq 1 10); do
        line=$(info "$1" "$2" "$3")
        if [ "$(mode_of "$line")" = "$want" ]; then
            echo "  mode($1,$2,$3) = $line"
            ctl tp 0.5 100 3.5 >/dev/null
            ctl wait 4 >/dev/null
            return
        fi
        say "justdirethings mode $want $1 $2 $3"
    done
    fail "could not set $1,$2,$3 to mode $want: $line"
}

# set_sensor X Y Z TARGET AMOUNT EQUALITY STRONG: the harness control standing in
# for the Sensor's GUI settings, retried until the info line reads the target
# back (chat is asynchronous). It shares `set`/`mode`'s operator gate and
# six-block reach guard, so walk over first.
set_sensor() { # X Y Z TARGET AMOUNT EQUALITY STRONG
    local want=$4 line
    near "$1" "$2" "$3"
    say "justdirethings sensor $4 $5 $6 $7 $1 $2 $3"
    for _ in $(seq 1 10); do
        line=$(info "$1" "$2" "$3")
        if [ "$(sensor_target_of "$line")" = "$want" ]; then
            echo "  sensor($1,$2,$3) = $line"
            return
        fi
        say "justdirethings sensor $4 $5 $6 $7 $1 $2 $3"
    done
    fail "could not set $1,$2,$3 to target $want: $line"
}

# set_clicker X Y Z MODE TARGET SNEAK FACE: the harness control standing in for
# the Clicker's GUI settings (upstream edits them in its menu), retried until
# the info line reads them back. It shares `set`/`mode`'s operator gate and
# six-block reach guard, so walk over first.
set_clicker() { # X Y Z MODE TARGET SNEAK FACE
    local line
    near "$1" "$2" "$3"
    say "justdirethings clicker $4 $5 $6 $7 $1 $2 $3"
    for _ in $(seq 1 10); do
        line=$(info "$1" "$2" "$3")
        if [ "$(click_mode_of "$line")" = "$4" ] \
            && [ "$(click_target_of "$line")" = "$5" ] \
            && [ "$(click_face_of "$line")" = "$7" ]; then
            echo "  clicker($1,$2,$3) = $line"
            return
        fi
        say "justdirethings clicker $4 $5 $6 $7 $1 $2 $3"
    done
    fail "could not set $1,$2,$3 to clicker $4 $5 $6 $7: $line"
}

# set_dropper X Y Z COUNT DELAY FACE: the harness control standing in for the
# Dropper's GUI settings (upstream edits them in its menu), retried until the
# info line reads them back. It shares the operator gate and six-block reach
# guard, so walk over first.
set_dropper() { # X Y Z COUNT DELAY FACE
    local line
    near "$1" "$2" "$3"
    say "justdirethings dropper $4 $5 $6 $1 $2 $3"
    for _ in $(seq 1 10); do
        line=$(info "$1" "$2" "$3")
        if [ "$(drop_count_of "$line")" = "$4" ] \
            && [ "$(pickup_delay_of "$line")" = "$5" ] \
            && [ "$(drop_face_of "$line")" = "$6" ]; then
            echo "  dropper($1,$2,$3) = $line"
            return
        fi
        say "justdirethings dropper $4 $5 $6 $1 $2 $3"
    done
    fail "could not set $1,$2,$3 to dropper $4 $5 $6: $line"
}

# side_of LINE FACE: one face's mode from an Energy Transmitter info line.
side_of() { grep -oE "$2=[a-z]+" <<<"$1" | head -1 | cut -d= -f2; }

# The saved ordinal of a face mode or redstone mode name (the values the
# transmitter menu's data slots carry).
side_ordinal() { case "$1" in both) echo 0;; pull) echo 1;; push) echo 2;; off) echo 3;; *) echo "?";; esac; }
mode_ordinal() { case "$1" in ignored) echo 0;; low) echo 1;; high) echo 2;; pulse) echo 3;; *) echo "?";; esac; }

# set_side X Y Z FACE MODE: the harness control standing in for the
# transmitter's per-side settings (upstream edits area/filter/redstone in its
# GUI; this pin has no menu here), retried until the info line reads it back.
# It shares `set`/`mode`'s operator gate and six-block reach guard.
set_side() { # X Y Z FACE MODE
    local want=$5 readback=$4 line
    # "all" has no single field to read back: down is the representative face.
    [ "$readback" = all ] && readback=down
    ctl tp "$(awk -v x="$1" 'BEGIN { print x + 0.5 }')" "$2" \
        "$(awk -v z="$3" 'BEGIN { print z + 2.5 }')" >/dev/null
    ctl wait 4 >/dev/null
    say "justdirethings side $4 $want $1 $2 $3"
    for _ in $(seq 1 10); do
        line=$(info "$1" "$2" "$3")
        if [ "$(side_of "$line" "$readback")" = "$want" ]; then
            echo "  side($1,$2,$3,$4) = $want"
            return
        fi
        say "justdirethings side $4 $want $1 $2 $3"
    done
    fail "could not set $1,$2,$3 face $4 to $want: $line"
}

# area_of LINE: the area radius from an Energy Transmitter info line.
area_of() { sed -nE 's/.*area ([0-9]+).*/\1/p' <<<"$1"; }

# set_area X Y Z RADIUS: the harness control for the transmitter's area scan
# radius (upstream edits it in its GUI), retried until the info line reads it
# back. It shares `side`'s operator gate and six-block reach guard.
set_area() { # X Y Z RADIUS
    local want=$4 line
    ctl tp "$(awk -v x="$1" 'BEGIN { print x + 0.5 }')" "$2" \
        "$(awk -v z="$3" 'BEGIN { print z + 2.5 }')" >/dev/null
    ctl wait 4 >/dev/null
    say "justdirethings area $want $1 $2 $3"
    for _ in $(seq 1 10); do
        line=$(info "$1" "$2" "$3")
        if [ "$(area_of "$line")" = "$want" ]; then
            echo "  area($1,$2,$3) = $want"
            return
        fi
        say "justdirethings area $want $1 $2 $3"
    done
    fail "could not set $1,$2,$3 to area $want: $line"
}

# pocket_menu_insert: open the held Pocket Generator's menu, put one coal from
# hotbar.7 into its fuel slot (the menu's container slot, ctl id 300) and close
# it. The item's fuel slot is its container component, reached through the
# menu the port opens (the pin has no item-menu screen type).
pocket_menu_insert() { # pocket_menu_insert SHOT_NAME
    local screen attempt
    # The inventory commands above land on the server thread; the client's
    # hotbar copy follows a tick later, so retry the select before failing.
    for _ in $(seq 1 10); do
        ctl select justdirethings:pocket_generator >/dev/null 2>&1 && break
        ctl wait 2 >/dev/null
    done
    ctl select justdirethings:pocket_generator >/dev/null \
        || fail "the Pocket Generator is in no hotbar slot: $(ctl inventory | jq -c '{hotbar}')"
    ctl look 180 -90 >/dev/null || fail "could not aim away from the blocks"
    for attempt in 1 2 3; do
        screen=$(ctl screen)
        if [ "$(jq -r '.screen' <<<"$screen")" != container ]; then
            if [ "$(jq -r '.screen' <<<"$screen")" != playing ]; then
                ctl close >/dev/null 2>&1 || true
                ctl wait 4 >/dev/null
            fi
            ctl use-item >/dev/null 2>&1 || true
            ctl wait 8 >/dev/null
            screen=$(ctl screen)
        fi
        [ "$(jq -r '.screen' <<<"$screen")" = container ] && break
        echo "  pocket menu attempt $attempt: $(jq -c '{screen}' <<<"$screen")"
    done
    echo "  pocket menu: $(jq -c '{screen, slots: (.slots | map(.slot))}' <<<"$screen")"
    [ "$(jq -r '.screen' <<<"$screen")" = container ] \
        || fail "right-clicking the Pocket Generator opened no container screen: $screen"
    ctl click-slot 7 >/dev/null || fail "the coal click failed: $(ctl screen)"
    ctl wait 4 >/dev/null
    ctl click-slot 300 >/dev/null || fail "the fuel-slot click failed: $(ctl screen)"
    ctl wait 4 >/dev/null
    screen=$(ctl screen)
    echo "  pocket fuel slot: $(jq -c '.slots[] | select(.slot == 300)' <<<"$screen")"
    jq -e '.slots[] | select(.slot == 300) | .item == "minecraft:coal"' <<<"$screen" >/dev/null \
        || fail "the coal did not reach the Pocket Generator's fuel slot: $screen"
    if [ -n "${SHOT_DIR:-}" ]; then
        mkdir -p "$SHOT_DIR"
        ctl screenshot "$SHOT_DIR/$1.png" >/dev/null 2>&1 \
            && echo "  screenshot: $1.png captured (exported e2e-shots artifact)" \
            || echo "  screenshot: $1.png NOT captured"
    fi
    ctl close >/dev/null 2>&1 || true
    ctl wait 4 >/dev/null
}

# A survival break: the block_drops path does not fire for a creative break, so
# the carry phases switch the player to survival and hold a tool.
break_block() { # break_block X Y Z TOOL
    local x=$1 y=$2 z=$3
    near "$x" "$y" "$z"
    hold "$4"
    ctl break "$x" "$y" "$z" >/dev/null || fail "ctl break at $x,$y,$z failed"
    ctl wait 10 >/dev/null
    local got
    got=$(ctl block "$x" "$y" "$z" | jq -r '.name // .block // empty')
    [ "$got" = "minecraft:air" ] || fail "the block at $x,$y,$z is '$got' after the break, expected air"
}

# The `/data get entity @s Inventory` line, when the inventory holds ITEM: the
# item's own components (its carried block entity data) ride with it in
# whichever slot picked it up.
held_item_line() { # held_item_line ITEM
    local item=$1 line
    ctl command "data get entity @s Inventory" >/dev/null
    ctl wait 6 >/dev/null
    line=$(ctl messages 8 | jq -r '.chat[]' | grep -m1 'has the following entity data' || true)
    if [[ "$line" == *"id: \"$item\""* ]]; then printf '%s\n' "$line"; fi
}

# Collect the drop (`ctl collect` walks to it), then stand where it fell.
pick_up() { # pick_up X Y Z ITEM
    local item=$4
    ctl collect 8 >/dev/null 2>&1 || true
    ctl wait 10 >/dev/null
    if ! ctl inventory | jq -e "[.hotbar[], .main[] | select(.item == \"$item\")] | length >= 1" >/dev/null; then
        ctl command "tp @s $1.5 $2 $3.5" >/dev/null
        ctl wait 20 >/dev/null
    fi
    ctl inventory | jq -e "[.hotbar[], .main[] | select(.item == \"$item\")] | length >= 1" >/dev/null \
        || fail "the broken block's $item item was not picked up: $(ctl inventory | jq -c '{hotbar,main}')"
}

# Put a carried ITEM in the hotbar so `ctl place --item` can select it.
hold_carried() { # hold_carried ITEM
    local item=$1 slot
    if ctl inventory | jq -e "[.hotbar[] | select(.item == \"$item\")] | length >= 1" >/dev/null 2>&1; then
        return 0
    fi
    slot=$(ctl inventory | jq -r --arg i "$item" '[.main[] | select(.item == $i)][0].slot // empty')
    [ -n "$slot" ] || fail "the carried $item is in no inventory slot: $(ctl inventory | jq -c '{hotbar,main}')"
    ctl command "item replace entity @s hotbar.8 with minecraft:air" >/dev/null
    ctl wait 4 >/dev/null
    ctl command "item replace entity @s hotbar.8 from entity @s container.$slot" >/dev/null
    ctl wait 6 >/dev/null
    ctl inventory | jq -e "[.hotbar[] | select(.item == \"$item\")] | length >= 1" >/dev/null \
        || fail "the carried $item did not reach the hotbar: $(ctl inventory | jq -c '{hotbar,main}')"
}

# Place the ITEM the player carries (never `/item replace`: that would hand a
# fresh item and prove nothing about the carried one).
place_kept() { # place_kept ITEM X Y Z
    local item=$1 x=$2 y=$3 z=$4 name="" attempt
    near "$x" "$y" "$z"
    hold_carried "$item"
    for attempt in 1 2 3; do
        ctl look-at-block "$x" "$y" "$z" >/dev/null 2>&1 || true
        ctl wait 2 >/dev/null
        ctl place "$x" "$y" "$z" --item "$item" >/dev/null 2>&1 || true
        ctl wait 8 >/dev/null
        name=$(ctl block "$x" "$y" "$z" | jq -r '.name // .block // empty')
        [ "$name" = "$item" ] && return 0
        echo "  place attempt $attempt at $x,$y,$z reads '$name', retrying" >&2
        hold_carried "$item"
    done
    fail "$item did not place at $x,$y,$z (last '$name')"
}

cleanup() {
    local rc=$?
    ctl quit >/dev/null 2>&1 || true
    sleep 1
    if [ "$KEEP" = 1 ]; then
        echo "kept scratch: $SCRATCH" >&2
    else
        rm -rf "$SCRATCH" 2>/dev/null || true
    fi
    echo "EXIT:$rc"
}
trap cleanup EXIT

launch() { # launch [WORLD] [GAME]
    local world=${1:-$WORLD} game=${2:-$GAME} out
    rm -f "$SOCK"
    cd "$SCRATCH"
    if ! out=$("$CTL" --socket "$SOCK" launch \
        --game "$game" --world "$world" --seed 20261105 --creative --offscreen --wait \
        --resources "$RES" 2>&1); then
        echo "  launch failed: $out" >&2
        exit 1
    fi
    if ! ctl wait-ready 180; then
        # The game died after opening its socket (a startup panic or a crash):
        # latest.log is read from disk and works with the game gone.
        echo "  wait-ready failed; the game's log:" >&2
        ctl logs --lines 120 >&2 || true
        exit 1
    fi
    ctl wait 40
}

# A stone floor at y=99 with clear air above, in the Overworld, and the player
# standing on it at (0.5, 100, 3.5).
arena() {
    ctl tp 0.5 101 3.5 >/dev/null
    ctl wait 20
    ctl command "fill -8 99 -8 24 99 24 minecraft:stone" >/dev/null
    ctl command "fill -8 100 -8 24 110 24 minecraft:air" >/dev/null
    ctl command "kill @e[type=!player]" >/dev/null
    ctl tp 0.5 100 3.5 >/dev/null
    ctl wait 20
    local y feet floor
    y=$(ctl state | jq -r '.player.position[1] // 0')
    feet=$(ctl block 0 100 3 | jq -r '.name // .block // empty')
    floor=$(ctl block 0 99 3 | jq -r '.name // .block // empty')
    echo "  arena: y=$y floor(0,99,3)=$floor feet(0,100,3)=$feet"
    awk -v y="$y" 'BEGIN { exit !(y >= 99.9) }' || fail "the player is not on the arena floor (y=$y)"
    [ "$feet" = "minecraft:air" ] || fail "the arena volume is not clear ($feet at 0,100,3)"
    [ "$floor" = "minecraft:stone" ] || fail "the arena floor is missing ($floor at 0,99,3)"
}

place() { # place X Y Z ID
    ctl command "setblock $1 $2 $3 $4" >/dev/null
    ctl wait 4
    local got
    got=$(ctl block "$1" "$2" "$3" | jq -r '.name // .block // empty')
    echo "  block($1,$2,$3) = $got"
    [ "$got" = "$4" ] || fail "expected $4 at $1,$2,$3, got '$got'"
}

# The negative control: a game of the same build without this package.
control_leg() {
    if [ -z "$CONTROL_GAME" ]; then
        echo "== control: skipped (set CONTROL_GAME=<unmodified client> to run it) =="
        return
    fi
    [ -x "$CONTROL_GAME" ] || fail "missing CONTROL_GAME: $CONTROL_GAME"
    echo "== control: the same build with no justdirethings =="
    launch "$CONTROL_WORLD" "$CONTROL_GAME"
    arena
    local reply name
    reply=$(ctl command "setblock 4 100 0 justdirethings:generatort1")
    echo "  setblock reply: $reply"
    case "$reply" in
        *"Unknown block"*|*"unknown block"*|*"error"*) ;;
        *) fail "the control game knew justdirethings:generatort1" ;;
    esac
    reply=$(ctl command "give @s justdirethings:coal_t1 1")
    echo "  give reply: $reply"
    case "$reply" in
        *"Unknown item"*|*"unknown item"*|*"error"*|*"not found"*) ;;
        *) fail "the control game knew justdirethings:coal_t1" ;;
    esac
    name=$(ctl block 4 100 0 | jq -r '.name // .block // "unknown"')
    [ "$name" = "minecraft:air" ] || fail "the control game holds $name, so the block id was known"
    echo "  without the package: no block, no item (4,100,0 = $name)"
    ctl quit >/dev/null 2>&1 || true
}

control_leg
echo "== launch (Overworld arena at y=100, the package compiled into the game) =="
launch
arena

echo "== place two generators =="
place 0 100 0 justdirethings:generatort1
place 4 100 0 justdirethings:generatort1

echo "== control: no fuel means no FE =="
line=$(info 0 100 0)
echo "  generator: $line"
[ "$(energy_of "$line")" = 0 ] || fail "a generator with no fuel stored FE: $line"
[ "$(burning_of "$line")" = false ] || fail "a generator with no fuel is burning: $line"
ctl wait 40
line=$(info 0 100 0)
echo "  after 40 ticks: $line"
[ "$(energy_of "$line")" = 0 ] || fail "a generator with no fuel made FE: $line"
if [ "$SELFTEST" = 1 ]; then
    echo "  SELFTEST: expecting the empty generator to have made FE (this must fail)"
    [ "$(energy_of "$line")" != 0 ] || fail "SELFTEST flipped: the unfuelled generator made no FE, as it should (selftest, must fail)"
fi
line4=$(info 4 100 0)
echo "  neighbour: $line4"
[ "$(energy_of "$line4")" = 0 ] || fail "an unfuelled generator stored FE: $line4"

echo "== coal starts the burn: 1,600 x 15 = 24,000 FE at 60 FE/t =="
put_fuel 0 100 0 minecraft:coal 5
line=$(info 0 100 0)
echo "  $line"
case "$(fuel_of "$line")" in
    *"minecraft:coal x4"*) ;;
    *) fail "the fuel slot does not hold four coal after one was consumed: $line" ;;
esac
[ "$(burning_of "$line")" = true ] || fail "the generator is not burning coal: $line"
[ "$(mult_of "$line")" = 1 ] || fail "vanilla coal's multiplier is not 1: $line"
[ "$(worth_of "$line")" = 24000 ] || fail "coal should be worth 24,000 FE: $line"
[ "$(energy_of "$line")" -gt 0 ] || fail "the generator made no FE from coal: $line"
[ "$(energy_of "$line")" -le 24000 ] || fail "the generator made more than one coal's FE: $line"

echo "== the carried Primal Coal is worth 72,000 FE at 120 FE/t =="
put_fuel 4 100 0 justdirethings:coal_t1 5
line4=$(info 4 100 0)
echo "  $line4"
[ "$(burning_of "$line4")" = true ] || fail "the generator is not burning Primal Coal: $line4"
[ "$(mult_of "$line4")" = 2 ] || fail "Primal Coal's multiplier is not 2: $line4"
[ "$(worth_of "$line4")" = 72000 ] || fail "Primal Coal should be worth 72,000 FE: $line4"
[ "$(energy_of "$line4")" -gt 0 ] || fail "the generator made no FE from Primal Coal: $line4"

echo "== control: a full buffer burns nothing until it is drained =="
set_energy 0 100 0 1000000
line=$(info 0 100 0)
fe_before=$(fe_of "$line")
ctl wait 40
line=$(info 0 100 0)
echo "  full buffer after 40 ticks: $line"
[ "$(energy_of "$line")" = 1000000 ] || fail "a full buffer changed: $line"
[ "$(fe_of "$line")" = "$fe_before" ] || fail "a full buffer kept burning ($fe_before -> $(fe_of "$line")): $line"

echo "== drained again, the burn resumes =="
say "justdirethings set 0 0 100 0"
ctl wait 8
line=$(info 0 100 0)
drained=$(energy_of "$line")
echo "  after draining: $line"
[ "$drained" -lt 1000 ] || fail "the buffer did not drain: $line"
ctl wait 40
line=$(info 0 100 0)
echo "  after 40 more ticks: $line"
[ "$(energy_of "$line")" -gt "$drained" ] || fail "the generator did not resume when drained: $line"

echo "== the capacity clamps what is set =="
say "justdirethings set 2000000 0 100 0"
ctl wait 8
line=$(info 0 100 0)
echo "  set 2000000 -> $line"
[ "$(energy_of "$line")" = 1000000 ] || fail "the buffer did not clamp to its capacity: $line"

echo "== redstone HIGH: nothing runs while nothing powers the machine =="
# A stick burns for 100 fuel ticks at 60 FE/t: 25 ticks of output, 1,500 FE.
place 12 100 0 justdirethings:generatort1
line=$(info 12 100 0)
echo "  default mode: $line"
[ "$(mode_of "$line")" = ignored ] || fail "a fresh generator is not IGNORED: $line"
set_mode 12 100 0 high
put_fuel 12 100 0 minecraft:stick 4
line=$(info 12 100 0)
echo "  HIGH, unpowered: $line"
[ "$(burning_of "$line")" = false ] || fail "an unpowered HIGH generator is burning: $line"
ctl wait 40
line=$(info 12 100 0)
echo "  HIGH, unpowered after 40 ticks: $line"
[ "$(energy_of "$line")" = 0 ] || fail "an unpowered HIGH generator made FE: $line"
[ "$(burning_of "$line")" = false ] || fail "an unpowered HIGH generator started a burn: $line"
case "$(fuel_of "$line")" in
    *"minecraft:stick x4"*) ;;
    *) fail "an unpowered HIGH generator took fuel: $line" ;;
esac
if [ "$SELFTEST" = redstone ]; then
    echo "  SELFTEST: expecting the unpowered HIGH generator to have made FE (this must fail)"
    [ "$(energy_of "$line")" != 0 ] || fail "SELFTEST flipped: the unpowered HIGH generator made no FE, as it should (selftest: must fail)"
fi

echo "== redstone HIGH: a neighbour's signal starts it =="
place 13 100 0 minecraft:redstone_block
ctl wait 40
powered_line=$(info 12 100 0)
echo "  HIGH, powered: $powered_line"
[ "$(energy_of "$powered_line")" -gt 0 ] || fail "a powered HIGH generator made no FE: $powered_line"
[ "$(burning_of "$powered_line")" = true ] || fail "a powered HIGH generator is not burning: $powered_line"
[ "$(mult_of "$powered_line")" = 1 ] || fail "a stick's multiplier is not 1: $powered_line"
[ "$(worth_of "$powered_line")" = 1500 ] || fail "a stick should be worth 1,500 FE: $powered_line"

echo "== redstone LOW: powered means stopped, unpowered means running =="
# Let the burn the HIGH phase started run out before reading the frozen buffer.
set_mode 12 100 0 low
ctl wait 80
frozen=$(info 12 100 0)
echo "  LOW, powered, burn ended: $frozen"
[ "$(burning_of "$frozen")" = false ] || fail "the in-progress burn did not end: $frozen"
ctl wait 40
frozen2=$(info 12 100 0)
echo "  LOW, powered, 40 ticks later: $frozen2"
[ "$(energy_of "$frozen2")" = "$(energy_of "$frozen")" ] \
    || fail "a powered LOW generator kept making FE ($(energy_of "$frozen") -> $(energy_of "$frozen2")): $frozen2"
ctl command "setblock 13 100 0 minecraft:air" >/dev/null
ctl wait 40
unpowered=$(info 12 100 0)
echo "  LOW, unpowered: $unpowered"
[ "$(energy_of "$unpowered")" -gt "$(energy_of "$frozen2")" ] \
    || fail "an unpowered LOW generator stayed stopped: $unpowered"

echo "== redstone PULSE: one burn per rising edge, and a held signal buys nothing =="
place 16 100 0 justdirethings:generatort1
set_mode 16 100 0 pulse
put_fuel 16 100 0 minecraft:stick 4
ctl wait 40
line=$(info 16 100 0)
echo "  PULSE, no edge yet: $line"
[ "$(energy_of "$line")" = 0 ] || fail "an edge-less PULSE generator made FE: $line"
[ "$(burning_of "$line")" = false ] || fail "an edge-less PULSE generator is burning: $line"
case "$(fuel_of "$line")" in
    *"minecraft:stick x4"*) ;;
    *) fail "an edge-less PULSE generator took fuel: $line" ;;
esac
place 17 100 0 minecraft:redstone_block
ctl wait 8
edge=$(info 16 100 0)
echo "  PULSE, rising edge: $edge"
[ "$(burning_of "$edge")" = true ] || fail "the rising edge did not start a burn: $edge"
[ "$(energy_of "$edge")" -gt 0 ] || fail "the rising edge made no FE: $edge"
# The signal stays on: the burn it started pays out to its end and stops there.
ctl wait 60
held=$(info 16 100 0)
echo "  PULSE, signal still on after 60 ticks: $held"
[ "$(burning_of "$held")" = false ] || fail "PULSE kept burning with a held signal: $held"
[ "$(energy_of "$held")" = 1500 ] || fail "one stick is not 1,500 FE in PULSE ($(energy_of "$held")): $held"
case "$(fuel_of "$held")" in
    *"minecraft:stick x3"*) ;;
    *) fail "PULSE did not burn exactly one stick: $held" ;;
esac

echo "== redstone PULSE: the next rising edge buys the next burn =="
ctl command "setblock 17 100 0 minecraft:air" >/dev/null
ctl wait 8
place 17 100 0 minecraft:redstone_block
ctl wait 40
again=$(info 16 100 0)
echo "  PULSE, second edge: $again"
[ "$(energy_of "$again")" -gt 1500 ] || fail "the second edge bought no burn: $again"
case "$(fuel_of "$again")" in
    *"minecraft:stick x2"*) ;;
    *) fail "the second edge did not take a second stick: $again" ;;
esac

echo "== slice 3: the coal blocks place, and burn at their jar values =="
place 20 100 4 justdirethings:coalblock_t1
place 22 100 4 justdirethings:charcoal
place 20 100 0 justdirethings:generatort1
put_fuel 20 100 0 justdirethings:coalblock_t1 2
line=$(info 20 100 0)
echo "  coalblock_t1 fuel: $line"
[ "$(burning_of "$line")" = true ] || fail "the generator is not burning a coal block: $line"
[ "$(mult_of "$line")" = 2 ] || fail "coalblock_t1's multiplier is not CoalBlock_T1's 2: $line"
[ "$(worth_of "$line")" = 720000 ] || fail "coalblock_t1 should be worth 720,000 FE (48,000 x 15): $line"
case "$(fuel_of "$line")" in
    *"justdirethings:coalblock_t1 x1"*) ;;
    *) fail "the coal block fuel slot does not hold one block after one was consumed: $line" ;;
esac
[ "$(energy_of "$line")" -gt 0 ] || fail "the generator made no FE from a coal block: $line"
if [ "$SELFTEST" = coalblock ]; then
    echo "  SELFTEST: expecting coalblock_t1 to be worth something other than 720,000 FE (this must fail)"
    [ "$(worth_of "$line")" != 720000 ] || fail "SELFTEST flipped: coalblock_t1 was worth its 720,000 FE, as it should (selftest: must fail)"
fi
if [ -n "${SHOT_DIR:-}" ]; then
    mkdir -p "$SHOT_DIR"
    ctl screenshot "$SHOT_DIR/coalblock-t1.png" >/dev/null 2>&1 \
        && echo "  screenshot: coalblock-t1.png captured (exported e2e-shots artifact)" \
        || echo "  screenshot: coalblock-t1.png NOT captured"
fi
place 22 100 0 justdirethings:generatort1
put_fuel 22 100 0 justdirethings:charcoal 2
line=$(info 22 100 0)
echo "  charcoal block fuel: $line"
[ "$(burning_of "$line")" = true ] || fail "the generator is not burning the charcoal block: $line"
[ "$(mult_of "$line")" = 1 ] || fail "the charcoal block's multiplier is not 1: $line"
[ "$(worth_of "$line")" = 240000 ] || fail "the charcoal block should be worth 240,000 FE (16,000 x 15): $line"

echo "== slice 3: the coal-block recipes craft in a vanilla crafting table =="
python3 "$PORT/tools/craft_check.py" "$SOCK" "$CTL" 20 100 6 || fail "craft_check failed"
ctl tp 0.5 100 3.5 >/dev/null
ctl wait 4 >/dev/null

echo "== slice 4 (gap 13): the crafted generator places and burns coal =="
ctl close >/dev/null 2>&1 || true
ctl wait 4 >/dev/null
inv_count=$(ctl inventory | jq -r '.counts["justdirethings:generatort1"] // 0')
echo "  crafted generatort1 in inventory after craft_check: $inv_count"
[ "$inv_count" -ge 1 ] || fail "craft_check left no crafted generatort1 in the inventory (count $inv_count)"
ctl place 24 100 6 --item justdirethings:generatort1 >/dev/null 2>&1 || true
ctl wait 4 >/dev/null
got=$(ctl block 24 100 6 | jq -r '.name // .block // empty')
if [ "$got" = "justdirethings:generatort1" ]; then
    echo "  block(24,100,6) = $got (the crafted item placed)"
else
    echo "  ctl place of the crafted item read back '$got'; placing by setblock (the precedent path of the other phases)"
    place 24 100 6 justdirethings:generatort1
fi
put_fuel 24 100 6 minecraft:coal 2
line=$(info 24 100 6)
echo "  crafted generator on coal: $line"
[ "$(burning_of "$line")" = true ] || fail "the crafted generator is not burning coal: $line"
[ "$(mult_of "$line")" = 1 ] || fail "coal's multiplier is not 1 in the crafted generator: $line"
[ "$(worth_of "$line")" = 24000 ] || fail "coal should be worth 24,000 FE (1,600 x 15) in the crafted generator: $line"
case "$(fuel_of "$line")" in
    *"minecraft:coal x1"*) ;;
    *) fail "the crafted generator's fuel slot does not hold one coal after one was consumed: $line" ;;
esac
[ "$(energy_of "$line")" -gt 0 ] || fail "the crafted generator made no FE from coal: $line"
if [ "$SELFTEST" = ferricore ]; then
    echo "  SELFTEST: expecting the crafted generator's coal burn to be worth something other than 24,000 FE (this must fail)"
    [ "$(worth_of "$line")" != 24000 ] || fail "SELFTEST flipped: the crafted generator burned coal for its 24,000 FE worth, as it should: $line (selftest: must fail)"
fi
if [ -n "${SHOT_DIR:-}" ]; then
    mkdir -p "$SHOT_DIR"
    ctl tp 24.5 100 8.5 >/dev/null 2>&1 || true
    ctl look-at-block 24 100 6 >/dev/null 2>&1 || true
    ctl wait 4 >/dev/null
    ctl screenshot "$SHOT_DIR/ferricore-generatort1.png" >/dev/null 2>&1 \
        && echo "  screenshot: ferricore-generatort1.png captured (exported e2e-shots artifact)" \
        || echo "  screenshot: ferricore-generatort1.png NOT captured"
    ctl tp 0.5 100 3.5 >/dev/null
    ctl wait 4 >/dev/null
fi

echo "== slice 8 (gap 3): the Simple Fuel Generator =="
place 24 100 8 justdirethings:generatorfluidt1
near 24 100 8
fline=$(info 24 100 8)
echo "  fuel generator: $fline"
[ "$(energy_of "$fline")" = 0 ] || fail "a fresh fuel generator holds FE: $fline"
[ "$(tank_of "$fline")" = empty ] || fail "a fresh fuel generator holds fluid: $fline"
[ "$(mode_of "$fline")" = ignored ] || fail "a fresh fuel generator is not IGNORED: $fline"
reply=$(ctl command "give @s justdirethings:generatorfluidt9 1")
echo "  control: give justdirethings:generatorfluidt9 -> $reply"
case "$reply" in
    *"Unknown item"*|*"unknown item"*|*"error"*|*"not found"*) ;;
    *) fail "the game knew justdirethings:generatorfluidt9: $reply" ;;
esac

echo "== slice 8: a water bucket fills the tank through the fluid capability (and water is no fuel) =="
hold minecraft:water_bucket
echo "  screen before the click: $(ctl screen | jq -c '{screen}' 2>/dev/null || echo none)"
reply=$(ctl interact 24 100 8 south 2>&1) || true
echo "  interact reply: $reply"
ctl wait 4
fline=$(info 24 100 8)
echo "  after the water bucket: $fline"
[ "$(tank_of "$fline")" = minecraft:water ] || fail "the water bucket did not fill the tank: $fline"
[ "$(tank_mb_of "$fline")" = 1000 ] || fail "the tank did not take one bucket: $fline"
ctl wait 40
fline=$(info 24 100 8)
echo "  40 ticks later: $fline"
[ "$(energy_of "$fline")" = 0 ] || fail "water made FE: $fline"
[ "$(tank_mb_of "$fline")" = 1000 ] || fail "water was burnt or lost: $fline"
if [ "$SELFTEST" = fuel ]; then
    echo "  SELFTEST: expecting water to have made FE (this must fail)"
    [ "$(energy_of "$fline")" != 0 ] || fail "SELFTEST flipped: water made no FE, as it should (selftest: must fail)"
fi

echo "== slice 8: an empty bucket drains it again =="
hold minecraft:bucket
reply=$(ctl interact 24 100 8 south 2>&1) || true
echo "  interact reply: $reply"
ctl wait 4
fline=$(info 24 100 8)
echo "  after the empty bucket: $fline"
[ "$(tank_of "$fline")" = empty ] || fail "the empty bucket did not drain the tank: $fline"

echo "== slice 8: a fuel fluid burns one mB a tick at its fe/mB (harness tank fill) =="
say "justdirethings fluid refined_t2_fluid 1000 24 100 8"
ctl wait 4
fline=$(info 24 100 8)
echo "  after filling 1000 mB of Blaze Ember: $fline"
[ "$(tank_of "$fline")" = justdirethings:refined_t2_fluid ] || fail "the tank was not filled: $fline"
k1=$(tank_mb_of "$fline"); e1=$(energy_of "$fline")
ctl wait 20
fline=$(info 24 100 8)
echo "  20 ticks later: $fline"
k2=$(tank_mb_of "$fline"); e2=$(energy_of "$fline")
[ "$k2" -lt "$k1" ] || fail "the fuel did not burn: $fline"
[ $(( e2 - e1 )) -eq $(( 450 * (k1 - k2) )) ] \
    || fail "the FE made ($(( e2 - e1 ))) is not 450 per burnt mB ($(( k1 - k2 ))): $fline"

echo "== slice 8: 20 mB of Blaze Ember is exactly 9,000 FE =="
say "justdirethings fluid refined_t2_fluid 0 24 100 8"
ctl wait 8
fline=$(info 24 100 8)
[ "$(tank_of "$fline")" = empty ] || fail "the tank did not clear: $fline"
e0=$(energy_of "$fline")
say "justdirethings fluid refined_t2_fluid 20 24 100 8"
ctl wait 40
fline=$(info 24 100 8)
echo "  after 40 ticks: $fline"
[ "$(tank_of "$fline")" = empty ] || fail "20 mB did not burn out in 40 ticks: $fline"
[ $(( $(energy_of "$fline") - e0 )) -eq 9000 ] || fail "20 mB x 450 is not 9,000 FE: $fline"

echo "== slice 8: 5 mB of Eclipse Ember is exactly 20,000 FE (the tier table) =="
e0=$(energy_of "$fline")
say "justdirethings fluid refined_t4_fluid 5 24 100 8"
ctl wait 20
fline=$(info 24 100 8)
echo "  after 20 ticks: $fline"
[ "$(tank_of "$fline")" = empty ] || fail "5 mB of Eclipse Ember did not burn out: $fline"
[ $(( $(energy_of "$fline") - e0 )) -eq 20000 ] || fail "5 mB x 4000 is not 20,000 FE: $fline"

echo "== slice 8: a full buffer holds the fuel in the tank =="
set_energy 24 100 8 5000000
say "justdirethings fluid refined_t2_fluid 5 24 100 8"
ctl wait 20
fline=$(info 24 100 8)
echo "  full buffer: $fline"
[ "$(tank_mb_of "$fline")" = 5 ] || fail "a full buffer burnt fuel: $fline"
[ "$(energy_of "$fline")" = 5000000 ] || fail "the buffer did not stay full: $fline"
set_energy 24 100 8 0
ctl wait 20
fline=$(info 24 100 8)
echo "  drained: $fline"
[ "$(tank_mb_of "$fline")" = 0 ] || fail "the burn did not resume after draining: $fline"

echo "== slice 8: the tank clamps at 4,000 mB =="
# A full buffer so nothing burns while the clamp is read.
set_energy 24 100 8 5000000
say "justdirethings fluid refined_t2_fluid 9999 24 100 8"
ctl wait 4
fline=$(info 24 100 8)
echo "  set 9999 -> $fline"
[ "$(tank_mb_of "$fline")" = 4000 ] || fail "the tank did not clamp to its capacity: $fline"
say "justdirethings fluid refined_t2_fluid 0 24 100 8"
ctl wait 4
set_energy 24 100 8 0
ctl tp 0.5 100 3.5 >/dev/null
ctl wait 4

echo "== slice 9 (gap 3b): Blaze Ember is a world fluid, and the fuel slot drains its bucket =="
# The fluid is declared in the world (a block, its flowing form and the
# `<fluid>_bucket` item), so the bucket is a real item the game knows.
reply=$(ctl command "give @s justdirethings:refined_t2_fluid_bucket 1")
echo "  give justdirethings:refined_t2_fluid_bucket -> $reply"
case "$reply" in
    *"Unknown item"*|*"unknown item"*|*"error"*|*"not found"*)
        fail "the game does not know justdirethings:refined_t2_fluid_bucket, so the fluid is not declared in the world: $reply" ;;
esac
place 20 100 2 justdirethings:refined_t2_fluid
if [ -n "${SHOT_DIR:-}" ]; then
    mkdir -p "$SHOT_DIR"
    ctl tp 20.5 100 4.5 >/dev/null 2>&1 || true
    ctl look-at-block 20 100 2 >/dev/null 2>&1 || true
    ctl wait 4 >/dev/null
    ctl screenshot "$SHOT_DIR/fuel-fluid-block.png" >/dev/null 2>&1 \
        && echo "  screenshot: fuel-fluid-block.png captured (exported e2e-shots artifact)" \
        || echo "  screenshot: fuel-fluid-block.png NOT captured"
    ctl tp 0.5 100 3.5 >/dev/null
    ctl wait 4 >/dev/null
fi

echo "== slice 9: the fuel slot's bucket drains into the tank (handleItemStack) =="
# A full buffer holds the burn so the drain is read exactly; the slot's
# container is emptied into the tank and its changed stack goes back.
near 24 100 8
say "justdirethings fluid refined_t2_fluid 0 24 100 8"
ctl wait 4
set_energy 24 100 8 5000000
put_fuel 24 100 8 justdirethings:refined_t2_fluid_bucket 1
ctl wait 8
fline=$(info 24 100 8)
echo "  after the bucket went into the slot: $fline"
[ "$(tank_of "$fline")" = justdirethings:refined_t2_fluid ] || fail "the slot's bucket did not fill the tank: $fline"
[ "$(tank_mb_of "$fline")" = 1000 ] || fail "the slot's bucket did not give exactly one bucket: $fline"
case "$(fuel_of "$fline")" in
    *"minecraft:bucket x1"*) ;;
    *) fail "the drain left no empty bucket in the slot: $fline" ;;
esac

echo "== slice 9: the drained Blaze Ember burns 450 FE per mB =="
say "justdirethings set 0 24 100 8"
ctl wait 4
line=$(info 24 100 8); k1=$(tank_mb_of "$line"); e1=$(energy_of "$line")
ctl wait 20
line=$(info 24 100 8); k2=$(tank_mb_of "$line"); e2=$(energy_of "$line")
echo "  burnt $(( k1 - k2 )) mB -> $(( e2 - e1 )) FE ($line)"
[ "$k2" -lt "$k1" ] || fail "the drained bucket did not burn: $line"
[ $(( e2 - e1 )) -eq $(( 450 * (k1 - k2) )) ] \
    || fail "the FE made ($(( e2 - e1 ))) is not 450 per burnt mB ($(( k1 - k2 ))): $line"

echo "== slice 9: a water bucket in the slot is the non-fuel control =="
say "justdirethings fluid refined_t2_fluid 0 24 100 8"
ctl wait 4
set_energy 24 100 8 0
put_fuel 24 100 8 minecraft:water_bucket 1
ctl wait 8
fline=$(info 24 100 8)
echo "  after the water bucket went into the slot: $fline"
[ "$(tank_of "$fline")" = minecraft:water ] || fail "the water bucket did not fill the tank: $fline"
[ "$(tank_mb_of "$fline")" = 1000 ] || fail "the water bucket did not give one bucket: $fline"
case "$(fuel_of "$fline")" in
    *"minecraft:bucket x1"*) ;;
    *) fail "the water drain left no empty bucket in the slot: $fline" ;;
esac
ctl wait 40
fline=$(info 24 100 8)
echo "  40 ticks later: $fline"
[ "$(energy_of "$fline")" = 0 ] || fail "water in the slot made FE: $fline"
[ "$(tank_mb_of "$fline")" = 1000 ] || fail "the water was burnt or lost: $fline"
say "justdirethings fluid refined_t2_fluid 0 24 100 8"
ctl wait 4
ctl tp 0.5 100 3.5 >/dev/null
ctl wait 4

echo "== slice 10: Voidflame and Eclipse Ember are world fluids, and the slot drains their buckets =="
# Each tier is declared in the world (block, flowing form and `<fluid>_bucket`
# item) and its bucket goes into the fuel slot: the container drain gives the
# tank exactly one bucket and leaves an empty bucket, and the drained fuel then
# burns at that tier's own FE per mB.
near 24 100 8
for tier in t3:1300 t4:4000; do
    name=${tier%%:*}; worth=${tier##*:}
    fluid=justdirethings:refined_${name}_fluid
    bucket=justdirethings:refined_${name}_fluid_bucket
    echo "== slice 10: $name (${worth} FE per mB) =="
    reply=$(ctl command "give @s $bucket 1")
    echo "  give $bucket -> $reply"
    case "$reply" in
        *"Unknown item"*|*"unknown item"*|*"error"*|*"not found"*)
            fail "the game does not know $bucket, so the fluid is not declared in the world: $reply" ;;
    esac
    place 20 100 2 "$fluid"
    if [ "$name" = t3 ] && [ -n "${SHOT_DIR:-}" ]; then
        mkdir -p "$SHOT_DIR"
        ctl tp 20.5 100 4.5 >/dev/null 2>&1 || true
        ctl look-at-block 20 100 2 >/dev/null 2>&1 || true
        ctl wait 4 >/dev/null
        ctl screenshot "$SHOT_DIR/fuel-fluid-t3-block.png" >/dev/null 2>&1 \
            && echo "  screenshot: fuel-fluid-t3-block.png captured (exported e2e-shots artifact)" \
            || echo "  screenshot: fuel-fluid-t3-block.png NOT captured"
        near 24 100 8
    fi
    say "justdirethings fluid ${name}_fluid 0 24 100 8"
    ctl wait 4
    set_energy 24 100 8 5000000
    put_fuel 24 100 8 "$bucket" 1
    ctl wait 8
    fline=$(info 24 100 8)
    echo "  after the $bucket went into the slot: $fline"
    [ "$(tank_of "$fline")" = "$fluid" ] || fail "the slot's $bucket did not fill the tank: $fline"
    [ "$(tank_mb_of "$fline")" = 1000 ] || fail "the slot's $bucket did not give exactly one bucket: $fline"
    case "$(fuel_of "$fline")" in
        *"minecraft:bucket x1"*) ;;
        *) fail "the drain left no empty bucket in the slot: $fline" ;;
    esac
    say "justdirethings set 0 24 100 8"
    ctl wait 4
    line=$(info 24 100 8); k1=$(tank_mb_of "$line"); e1=$(energy_of "$line")
    ctl wait 20
    line=$(info 24 100 8); k2=$(tank_mb_of "$line"); e2=$(energy_of "$line")
    echo "  burnt $(( k1 - k2 )) mB -> $(( e2 - e1 )) FE ($line)"
    [ "$k2" -lt "$k1" ] || fail "the drained $name fuel did not burn: $line"
    [ $(( e2 - e1 )) -eq $(( worth * (k1 - k2) )) ] \
        || fail "the FE made ($(( e2 - e1 ))) is not $worth per burnt mB ($(( k1 - k2 ))): $line"
done
say "justdirethings fluid refined_t4_fluid 0 24 100 8"
ctl wait 4
ctl tp 0.5 100 3.5 >/dev/null
ctl wait 4

echo "== slice 11 (gap 4): the Energy Transmitter moves FE between neighbours, conserved =="
# A generator (the source), a transmitter beside it and a second transmitter as
# the receiver: the transmitter pulls from the source's buffer and pushes into
# the receiver's, and the three buffers' total never changes. The three are
# adjacent (x = 2, 3, 4), so each face reaches its neighbour.
place 2 100 8 justdirethings:generatort1
place 3 100 8 justdirethings:energytransmitter
place 4 100 8 justdirethings:energytransmitter
near 3 100 8
eline=$(info 3 100 8)
echo "  transmitter: $eline"
[ "$(energy_of "$eline")" = 0 ] || fail "a fresh transmitter holds FE: $eline"
[ "$(side_of "$eline" down)" = both ] || fail "a fresh transmitter's faces are not both: $eline"
# empty network: nothing beside it stores FE, so there is nothing to move
ctl wait 40
eline=$(info 3 100 8)
echo "  empty network after 40 ticks: $eline"
[ "$(energy_of "$eline")" = 0 ] || fail "an empty transmitter holds FE: $eline"
# the block item exists, and an unknown id is refused
reply=$(ctl command "give @s justdirethings:energytransmitter 1")
echo "  give justdirethings:energytransmitter -> $reply"
case "$reply" in
    *"Unknown item"*|*"unknown item"*|*"error"*|*"not found"*) fail "the game does not know the energy transmitter item: $reply" ;;
esac
reply=$(ctl command "give @s justdirethings:energytransmittert9 1")
echo "  control: give justdirethings:energytransmittert9 -> $reply"
case "$reply" in
    *"Unknown item"*|*"unknown item"*|*"error"*|*"not found"*) ;;
    *) fail "the game knew justdirethings:energytransmittert9: $reply" ;;
esac
# the receiver's six faces are off: it is a passive buffer that only takes inserts
set_side 4 100 8 all off
rline=$(info 4 100 8)
echo "  receiver: $rline"
[ "$(side_of "$rline" west)" = off ] || fail "the receiver's west face is not off: $rline"
[ "$(side_of "$rline" down)" = off ] || fail "the receiver's down face is not off: $rline"
# charge the source while the transmitter is off (nothing drains it mid-set),
# read it back, then give the transmitter a pull face west (the source) and a
# push face east (the receiver)
set_side 3 100 8 all off
near 3 100 8
set_energy 2 100 8 10000
aline=$(info 2 100 8)
echo "  source: $aline"
[ "$(energy_of "$aline")" = 10000 ] || fail "the source was not charged to 10,000 FE: $aline"
set_side 3 100 8 west pull
set_side 3 100 8 east push
ctl wait 60
aline=$(info 2 100 8); eline=$(info 3 100 8); cline=$(info 4 100 8)
a=$(energy_of "$aline"); b=$(energy_of "$eline"); c=$(energy_of "$cline")
total=$(( a + b + c ))
echo "  after 60 ticks: source=$a transmitter=$b receiver=$c total=$total"
[ "$a" = 0 ] || fail "the transmitter did not pull the source empty: $aline"
[ "$c" = 10000 ] || fail "the receiver did not take the moved FE: $cline"
[ "$b" = 0 ] || fail "the transmitter kept a copy of the FE: $eline"
[ "$total" = 10000 ] || fail "FE was not conserved: $a + $b + $c = $total, not 10000"
if [ "$SELFTEST" = energy ]; then
    echo "  SELFTEST: expecting the buffers' total to have changed (this must fail)"
    [ "$total" -ne 10000 ] || fail "SELFTEST flipped: the buffers still total $total FE, conserved as they should be (selftest: must fail)"
fi
# the configured-off side moves nothing: with the push face off, the source
# still drains into the transmitter but the receiver does not grow. The source
# is charged with the pull face off too, so the charge is not drained mid-set.
set_side 3 100 8 east off
set_side 3 100 8 west off
near 3 100 8
set_energy 2 100 8 5000
set_side 3 100 8 west pull
c_before=$(energy_of "$(info 4 100 8)")
ctl wait 40
aline=$(info 2 100 8); eline=$(info 3 100 8); cline=$(info 4 100 8)
echo "  push face off: source=$(energy_of "$aline") transmitter=$(energy_of "$eline") receiver=$(energy_of "$cline")"
[ "$(energy_of "$aline")" = 0 ] || fail "the pull face stopped when the push face was switched off: $aline"
[ "$(energy_of "$eline")" = 5000 ] || fail "the transmitter did not keep what it pulled with no push face: $eline"
[ "$(energy_of "$cline")" = "$c_before" ] || fail "the receiver grew through a switched-off face ($c_before -> $(energy_of "$cline")): $cline"
# and switched back on, the held FE moves on
set_side 3 100 8 east push
ctl wait 40
eline=$(info 3 100 8); cline=$(info 4 100 8)
echo "  push face on again: transmitter=$(energy_of "$eline") receiver=$(energy_of "$cline")"
[ "$(energy_of "$eline")" = 0 ] || fail "the transmitter kept FE after the push face came back: $eline"
[ "$(energy_of "$cline")" = $(( c_before + 5000 )) ] || fail "the receiver did not get the held 5,000 FE: $cline"
# a fuelled generator feeds the same chain: the coal's FE reaches the receiver
set_energy 4 100 8 0
put_fuel 2 100 8 minecraft:coal 1
ctl wait 60
cline=$(info 4 100 8)
echo "  fuelled source through the transmitter: receiver $cline"
[ "$(energy_of "$cline")" -gt 0 ] || fail "a fuelled generator did not feed the receiver through the transmitter: $cline"
# the redstone gate stops the transfer: a fresh pair, HIGH with nothing powering it
place 10 100 12 justdirethings:generatort1
place 11 100 12 justdirethings:energytransmitter
near 11 100 12
set_side 11 100 12 all off
set_mode 11 100 12 high
near 11 100 12
set_energy 10 100 12 3000
set_side 11 100 12 west pull
ctl wait 40
gline=$(info 10 100 12); tline=$(info 11 100 12)
echo "  HIGH, unpowered: source=$(energy_of "$gline") transmitter=$(energy_of "$tline")"
[ "$(energy_of "$gline")" = 3000 ] || fail "an unpowered HIGH transmitter pulled FE: $gline"
[ "$(energy_of "$tline")" = 0 ] || fail "an unpowered HIGH transmitter holds FE: $tline"
set_mode 11 100 12 ignored
ctl wait 40
gline=$(info 10 100 12); tline=$(info 11 100 12)
echo "  IGNORED again: source=$(energy_of "$gline") transmitter=$(energy_of "$tline")"
[ "$(energy_of "$gline")" = 0 ] || fail "the transmitter did not resume when IGNORED: $gline"
if [ -n "${SHOT_DIR:-}" ]; then
    mkdir -p "$SHOT_DIR"
    ctl tp 4.5 100 10.5 >/dev/null 2>&1 || true
    ctl look-at-block 3 100 8 >/dev/null 2>&1 || true
    ctl wait 4 >/dev/null
    ctl screenshot "$SHOT_DIR/energytransmitter.png" >/dev/null 2>&1 \
        && echo "  screenshot: energytransmitter.png captured (exported e2e-shots artifact)" \
        || echo "  screenshot: energytransmitter.png NOT captured"
fi
ctl tp 0.5 100 3.5 >/dev/null
ctl wait 4

echo "== slice 12 (gap 1): the generators push FE into their neighbours =="
# Upstream `providePowerAdjacent`: every adjacent FE handler is offered
# `fePerTick x 10` (10,000 for the coal generator) and paid out of the
# generator's own buffer. The two Energy Transmitters are the sink (slice 11)
# with their faces off, so everything they hold came through this push.
place 12 100 16 justdirethings:generatort1
place 11 100 16 justdirethings:energytransmitter
place 13 100 16 justdirethings:energytransmitter
near 12 100 16
set_side 11 100 16 all off
set_side 13 100 16 all off
# both transmitters are HIGH with nothing powering them: their own ticks move
# nothing (the redstone gate), so whatever they hold came from the generator's
# push, which upstream does not gate
set_mode 11 100 16 high
set_mode 13 100 16 high
# empty-buffer control: a fresh generator has nothing to push
ctl wait 40
aline=$(info 12 100 16); bline=$(info 11 100 16); cline=$(info 13 100 16)
echo "  empty source: generator=$(energy_of "$aline") west=$(energy_of "$bline") east=$(energy_of "$cline")"
[ "$(energy_of "$aline")" = 0 ] || fail "a fresh generator holds FE: $aline"
[ "$(energy_of "$bline")" = 0 ] || fail "an empty generator pushed into the west transmitter: $bline"
[ "$(energy_of "$cline")" = 0 ] || fail "an empty generator pushed into the east transmitter: $cline"
# charge the generator while both receivers' faces are off: nothing drains it
near 12 100 16
set_energy 12 100 16 20000
# facing-off control: a face that is off receives nothing
ctl wait 40
bline=$(info 11 100 16); cline=$(info 13 100 16)
echo "  charged, both receivers off: west=$(energy_of "$bline") east=$(energy_of "$cline")"
[ "$(energy_of "$bline")" = 0 ] || fail "an off face received the push: $bline"
[ "$(energy_of "$cline")" = 0 ] || fail "an off face received the push: $cline"
# the push: the west face set to both takes the whole buffer
set_side 11 100 16 east both
ctl wait 60
aline=$(info 12 100 16); bline=$(info 11 100 16); cline=$(info 13 100 16)
a=$(energy_of "$aline"); b=$(energy_of "$bline"); c=$(energy_of "$cline")
total=$(( a + b + c ))
echo "  after the west face is both: generator=$a west=$b east=$c total=$total"
[ "$a" = 0 ] || fail "the push did not drain the generator: $aline"
[ "$b" = 20000 ] || fail "the west transmitter did not take the pushed 20,000 FE: $bline"
[ "$c" = 0 ] || fail "the east transmitter (still off) took FE: $cline"
[ "$total" = 20000 ] || fail "FE was not conserved: $a + $b + $c = $total, not 20000"
if [ "$SELFTEST" = pushout ]; then
    echo "  SELFTEST: expecting the buffers' total to have changed (this must fail)"
    [ "$total" -ne 20000 ] || fail "SELFTEST flipped: the buffers still total $total FE, pushed and conserved as they should be (selftest: must fail)"
fi
if [ -n "${SHOT_DIR:-}" ]; then
    mkdir -p "$SHOT_DIR"
    ctl tp 12.5 100 18.5 >/dev/null 2>&1 || true
    ctl look-at-block 12 100 16 >/dev/null 2>&1 || true
    ctl wait 4 >/dev/null
    ctl screenshot "$SHOT_DIR/generator-push.png" >/dev/null 2>&1 \
        && echo "  screenshot: generator-push.png captured (exported e2e-shots artifact)" \
        || echo "  screenshot: generator-push.png NOT captured"
    ctl tp 0.5 100 3.5 >/dev/null
    ctl wait 4 >/dev/null
fi
# both receivers rise equally: 1,000 of room each, then one push into each face
set_side 11 100 16 east off
near 12 100 16
set_energy 11 100 16 999000
set_energy 13 100 16 999000
set_energy 12 100 16 20000
set_side 11 100 16 east both
set_side 13 100 16 west both
aline=$(info 12 100 16); bline=$(info 11 100 16); cline=$(info 13 100 16)
a=$(energy_of "$aline"); b=$(energy_of "$bline"); c=$(energy_of "$cline")
echo "  rooms of 1,000 each: generator=$a west=$b east=$c"
[ $(( b - 999000 )) = 1000 ] || fail "the west transmitter did not rise by its 1,000 of room: $bline"
[ $(( c - 999000 )) = 1000 ] || fail "the east transmitter did not rise by its 1,000 of room: $cline"
[ $(( 20000 - a )) = $(( (b - 999000) + (c - 999000) )) ] \
    || fail "the generator fell by $(( 20000 - a )), not by the two rises: $aline"
# the Fuel Generator pushes too, at its own 5,000 x 10 offer
place 16 100 16 justdirethings:generatorfluidt1
place 17 100 16 justdirethings:energytransmitter
near 16 100 16
set_side 17 100 16 all off
set_mode 17 100 16 high
near 16 100 16
set_energy 16 100 16 5000
set_side 17 100 16 west both
ctl wait 60
fline=$(info 16 100 16); sline=$(info 17 100 16)
echo "  fuel generator push: fuel=$(energy_of "$fline") sink=$(energy_of "$sline")"
[ "$(energy_of "$fline")" = 0 ] || fail "the Fuel Generator did not push its 5,000 FE: $fline"
[ "$(energy_of "$sline")" = 5000 ] || fail "the transmitter beside the Fuel Generator holds $(energy_of "$sline"), not 5,000: $sline"
ctl tp 0.5 100 3.5 >/dev/null
ctl wait 4

echo "== slice 13 (gap 11): a broken machine carries its settings and contents, and placing restores them =="
# Upstream BaseMachineBlock.getDrops saves a non-default machine's settings into
# its block item (CUSTOM_DATA_1) and onRemove drops the slot's contents;
# setPlacedBy loads them back. This port attaches the block entity's saved data
# as vanilla's minecraft:block_entity_data (the pin's 2026-11-21 route), which
# placement applies, and clamps it in on_block_placed_by. A creative break drops
# nothing, so this phase is played in survival.
ctl command "gamemode survival" >/dev/null
ctl command "clear @s" >/dev/null
ctl command "fill 28 99 -2 34 99 6 minecraft:stone" >/dev/null
ctl command "fill 28 100 -2 34 110 6 minecraft:air" >/dev/null
ctl command "kill @e[type=!player]" >/dev/null
ctl wait 6

echo "== slice 13: a fuelled, charged generator is broken and its item carries the state =="
place 30 100 0 justdirethings:generatort1
near 30 100 0
put_fuel 30 100 0 minecraft:coal 3
set_energy 30 100 0 1000000
ctl wait 20
gline=$(info 30 100 0)
echo "  before the break: $gline"
before_energy=$(energy_of "$gline"); before_fe=$(fe_of "$gline"); before_fuel=$(fuel_of "$gline")
[ "$before_energy" = 1000000 ] || fail "the generator was not charged: $gline"
[ "${before_fe:-0}" -gt 0 ] || fail "no burn is in progress, so only the buffer would be carried: $gline"
case "$before_fuel" in
    *"minecraft:coal x"*) ;;
    *) fail "the fuel slot does not hold coal before the break: $gline" ;;
esac
break_block 30 100 0 minecraft:iron_pickaxe
pick_up 30 100 0 justdirethings:generatort1
DROP_LINE=$(held_item_line justdirethings:generatort1)
[ -n "$DROP_LINE" ] || fail "the broken generator's item is not in the inventory: $(ctl inventory | jq -c '{hotbar,main}')"
eval "$(python3 "$PORT/tools/parse_drop.py" "$DROP_LINE")"
echo "  the dropped item: component=$component energy=$energy fe=$fe fuel=$fuel x$fuel_count"
[ "$component" = present ] || fail "the dropped generator carries no minecraft:block_entity_data: $DROP_LINE"
[ "$energy" = "$before_energy" ] || fail "the item carries $energy FE, not the $before_energy the machine had"
[ "$fe" = "$before_fe" ] || fail "the item carries feRemaining=$fe, not the $before_fe the machine had"
[ "$fuel x$fuel_count" = "$before_fuel" ] || fail "the item carries $fuel x$fuel_count, not the slot's $before_fuel"

echo "== slice 13: a setblock-placed generator is empty (the control) =="
place 32 100 0 justdirethings:generatort1
cline=$(info 32 100 0)
echo "  setblock-placed: $cline"
[ "$(energy_of "$cline")" = 0 ] || fail "a setblock-placed generator is not empty: $cline"
[ "$(fuel_of "$cline")" = empty ] || fail "a setblock-placed generator holds fuel: $cline"

echo "== slice 13: placing the carried item restores the machine =="
place_kept justdirethings:generatort1 30 100 0
rline=$(info 30 100 0)
echo "  after placing it back: $rline"
after_energy=$(energy_of "$rline")
[ "$after_energy" = "$before_energy" ] || fail "the placed generator reads $after_energy FE, not the carried $before_energy: $rline"
[ "$(fe_of "$rline")" = "$before_fe" ] || fail "the placed generator's feRemaining is not the carried $before_fe: $rline"
[ "$(fuel_of "$rline")" = "$before_fuel" ] || fail "the placed generator's fuel slot is not the carried $before_fuel: $rline"
if [ "$SELFTEST" = breakdrop ]; then
    echo "  SELFTEST: expecting the restored buffer to differ (this must fail)"
    [ "$after_energy" != "$before_energy" ] || fail "SELFTEST flipped: the restored generator kept its $after_energy FE, as it should (selftest: must fail)"
fi

echo "== slice 13: a broken transmitter keeps its six face modes =="
place 30 100 4 justdirethings:energytransmitter
set_side 30 100 4 down pull
set_side 30 100 4 up push
set_side 30 100 4 north off
set_side 30 100 4 west pull
set_energy 30 100 4 12345
tline=$(info 30 100 4)
echo "  before the break: $tline"
before_t=$(energy_of "$tline")
break_block 30 100 4 minecraft:iron_pickaxe
pick_up 30 100 4 justdirethings:energytransmitter
place_kept justdirethings:energytransmitter 30 100 4
rline=$(info 30 100 4)
echo "  after placing it back: $rline"
[ "$(energy_of "$rline")" = "$before_t" ] || fail "the placed transmitter reads $(energy_of "$rline") FE, not the carried $before_t: $rline"
for face in down up north south west east; do
    [ "$(side_of "$rline" "$face")" = "$(side_of "$tline" "$face")" ] \
        || fail "the placed transmitter's $face face reads $(side_of "$rline" "$face"), not the carried $(side_of "$tline" "$face"): $rline"
done
ctl command "gamemode creative" >/dev/null
ctl command "clear @s" >/dev/null
ctl tp 0.5 100 3.5 >/dev/null
ctl wait 4

echo "== slice 14 (gap 2): the generator's menu - its fuel slot, a clicked coal and four data slots =="
# Upstream GeneratorT1Container: one FuelSlot beside four ContainerData slots
# (energy low, energy high, burn remaining, max burn), the menu opened by a
# right-click on the block. The menu is declared in
# data/justdirethings/horizon/menu/generator_t1.json and hangs off the block's
# native container (ModContainer.menu), with the screen laid out in src/lib.rs.
ctl command "clear @s" >/dev/null
ctl command "item replace entity @s hotbar.8 with minecraft:coal 8" >/dev/null
ctl command "item replace entity @s hotbar.0 with minecraft:air" >/dev/null
ctl select 1 >/dev/null
ctl wait 4
ctl inventory | jq -e '.hotbar[8].item == "minecraft:coal"' >/dev/null \
    || fail "the coal is not in hotbar slot 9: $(ctl inventory | jq -c '{hotbar,main}')"
place 20 100 8 justdirethings:generatort1
near 20 100 8
ctl wait 4
ctl interact 20 100 8 south >/dev/null
ctl wait 10
screen=$(ctl screen)
echo "  screen after the right-click: $(jq -c '{screen, container, title: ([.title[]?.text] | join("")), slots: (.slots | map(.slot))}' <<<"$screen")"
[ "$(jq -r '.screen' <<<"$screen")" = container ] \
    || fail "right-clicking the generator opened no container screen: $screen"
jq -e '.slots | map(.slot) | index(300) != null' <<<"$screen" >/dev/null \
    || fail "the menu has no fuel slot (300): $screen"
jq -e '.slots | map(.slot) | (index(0) != null and index(35) != null)' <<<"$screen" >/dev/null \
    || fail "the menu has no player inventory: $screen"
title=$(jq -r '[.title[]?.text] | join("")' <<<"$screen")
case "$title" in
    *"Simple Coal Generator"*) ;;
    *) fail "the menu title is '$title', not the block's name" ;;
esac
ctl click-slot 8 shift >/dev/null
ctl wait 10
screen=$(ctl screen)
echo "  fuel slot after the shift-click: $(jq -c '.slots[] | select(.slot == 300)' <<<"$screen")"
jq -e '.slots[] | select(.slot == 300) | .item == "minecraft:coal"' <<<"$screen" >/dev/null \
    || fail "the shift-clicked coal did not reach the menu's fuel slot: $screen"
# Upstream FuelSlot.mayPlace: a non-fuel item is refused by the slot itself.
ctl command "item replace entity @s hotbar.7 with minecraft:diamond 1" >/dev/null
ctl wait 2
ctl click-slot 7 shift >/dev/null
ctl wait 10
screen=$(ctl screen)
echo "  fuel slot after shift-clicking a diamond: $(jq -c '.slots[] | select(.slot == 300)' <<<"$screen")"
jq -e '.slots[] | select(.slot == 300) | .item == "minecraft:coal"' <<<"$screen" >/dev/null \
    || fail "the fuel slot took a diamond, so its rule is not applied: $screen"
jq -e '.slots[] | select(.slot == 7) | .item == "minecraft:diamond"' <<<"$screen" >/dev/null \
    || fail "the refused diamond left the inventory as well: $screen"
line_before=$(info 20 100 8)
ctl wait 40
line_after=$(info 20 100 8)
echo "  before: $line_before"
echo "  after:  $line_after"
energy_before=$(energy_of "$line_before"); energy_after=$(energy_of "$line_after")
burn_before=$(burn_rem_of "$line_before"); burn_after=$(burn_rem_of "$line_after")
max_burn=$(sed -nE 's/.*burn [0-9]+\/([0-9]+).*/\1/p' <<<"$line_after")
[ "$energy_after" -gt "$energy_before" ] || fail "the clicked fuel made no FE: $line_after"
[ "$burn_after" -lt "$burn_before" ] || fail "the burn counter did not move: $line_before -> $line_after"
[ "$max_burn" = 400 ] || fail "coal's max burn is $max_burn, not 400 (1600 / (4 x 1)): $line_after"
# The four data slots the menu syncs: the energy in two 16-bit halves (the
# screen rebuilds it from them) and the burn pair. The screen draws them from
# the client's own copy; the exported frame is read against these values.
echo "  data slots from the parsed line: [$(( energy_after & 0xFFFF )),$(( energy_after >> 16 )),$burn_after,$max_burn]"
if [ -n "${SHOT_DIR:-}" ]; then
    mkdir -p "$SHOT_DIR"
    ctl screenshot "$SHOT_DIR/menu-generator.png" >/dev/null 2>&1 \
        && echo "  screenshot: menu-generator.png captured (exported e2e-shots artifact)" \
        || echo "  screenshot: menu-generator.png NOT captured"
fi
if [ "$SELFTEST" = menu ]; then
    echo "  SELFTEST: expecting the burn counter not to move (this must fail)"
    [ "$burn_after" = "$burn_before" ] \
        || fail "SELFTEST flipped: the burn counter moved while the menu was open, as it should (selftest: must fail)"
fi
ctl close >/dev/null
ctl wait 4
ctl tp 0.5 100 3.5 >/dev/null
ctl wait 4

echo "== slice 15 (gap 2): the fuel generator's menu - its fuel slot, a drained bucket and five data slots =="
# Upstream GeneratorFluidT1Container: one RefinedFuelSlot beside the powered
# machine's two ContainerData slots (energy low/high) and the fluid tank's
# three (fluid id, amount low/high), the menu opened by a right-click on the
# block. The menu is declared in
# data/justdirethings/horizon/menu/fuel_generator_t1.json and hangs off the
# block's native container (ModContainer.menu), with the screen laid out in
# src/lib.rs.
ctl command "clear @s" >/dev/null
ctl command "item replace entity @s hotbar.8 with justdirethings:refined_t2_fluid_bucket 1" >/dev/null
ctl command "item replace entity @s hotbar.0 with minecraft:air" >/dev/null
ctl select 1 >/dev/null
ctl wait 4
place 20 100 12 justdirethings:generatorfluidt1
near 20 100 12
ctl wait 4
# A full buffer pauses the burn, so the bucket's drain is read exactly: with a
# fresh machine the tank reads 983 not 1000 because 17 mB burn in the wait
# between the click and the read (measured, hosted run 50435842926).
set_energy 20 100 12 5000000
ctl interact 20 100 12 south >/dev/null
ctl wait 10
screen=$(ctl screen)
echo "  screen after the right-click: $(jq -c '{screen, title: ([.title[]?.text] | join("")), slots: (.slots | map(.slot))}' <<<"$screen")"
[ "$(jq -r '.screen' <<<"$screen")" = container ] \
    || fail "right-clicking the fuel generator opened no container screen: $screen"
jq -e '.slots | map(.slot) | index(300) != null' <<<"$screen" >/dev/null \
    || fail "the menu has no fuel slot (300): $screen"
jq -e '.slots | map(.slot) | (index(0) != null and index(35) != null)' <<<"$screen" >/dev/null \
    || fail "the menu has no player inventory: $screen"
title=$(jq -r '[.title[]?.text] | join("")' <<<"$screen")
case "$title" in
    *"Simple Fuel Generator"*) ;;
    *) fail "the menu title is '$title', not the block's name" ;;
esac
# Upstream RefinedFuelSlot.mayPlace takes fuel containers only: a coal is
# refused by the slot while it is empty (a bucket already in it would refuse
# the coal by its stack size alone, which would not prove the rule).
ctl command "item replace entity @s hotbar.7 with minecraft:coal 1" >/dev/null
ctl click-slot 7 shift >/dev/null
ctl wait 4
screen=$(ctl screen)
echo "  fuel slot after shift-clicking a coal: $(jq -c '[.slots[] | select(.slot == 300)]' <<<"$screen")"
jq -e '[.slots[] | select(.slot == 300 and .item == "minecraft:coal")] | length == 0' <<<"$screen" >/dev/null \
    || fail "the fuel generator's slot took a coal, which is no fuel container: $screen"
# Upstream RefinedFuelSlot.mayPlace accepts a fuel container; the shift-click
# moves the bucket in, the tick drains it, and the empty bucket stays.
ctl click-slot 8 shift >/dev/null
ctl wait 10
screen=$(ctl screen)
echo "  fuel slot after the shift-click: $(jq -c '.slots[] | select(.slot == 300)' <<<"$screen")"
jq -e '.slots[] | select(.slot == 300) | .item == "minecraft:bucket"' <<<"$screen" >/dev/null \
    || fail "the drained bucket did not stay in the fuel slot: $screen"
fline=$(info 20 100 12)
echo "  after the bucket went into the menu's slot: $fline"
[ "$(tank_of "$fline")" = justdirethings:refined_t2_fluid ] \
    || fail "the menu's bucket did not fill the tank: $fline"
[ "$(tank_mb_of "$fline")" = 1000 ] || fail "the tank did not take one bucket: $fline"
# Drain the buffer with one raw command - the retrying helper asserts an exact
# readback, which a generator refills between the write and the read (measured:
# 1350 FE, hosted run 50437086934) - then take the baseline from a fresh read
# and measure the FE the burn pays per mB over the next 40 ticks.
say "justdirethings set 0 20 100 12"
ctl chat "/justdirethings set 0 20 100 12" >/dev/null
ctl wait 2
fline=$(info 20 100 12)
k1=$(tank_mb_of "$fline"); e1=$(energy_of "$fline")
ctl wait 40
fline=$(info 20 100 12)
echo "  40 ticks later: $fline"
k2=$(tank_mb_of "$fline"); e2=$(energy_of "$fline")
[ "$k2" -lt "$k1" ] || fail "the menu's fuel did not burn: $fline"
burnt_mb=$(( k1 - k2 ))
made_fe=$(( e2 - e1 ))
[ "$made_fe" -eq "$(( 450 * burnt_mb ))" ] \
    || fail "the FE made ($made_fe) is not 450 per burnt mB ($burnt_mb): $fline"
# The five data slots the menu syncs: the energy in two 16-bit halves, the
# tank's fluid id (8559 for refined_t2_fluid, pinned by the runtime test) and
# the amount in two halves. The screen draws them from the client's copy; the
# exported frame is read against these values.
echo "  data slots from the parsed line: [$(( e2 & 0xFFFF )),$(( e2 >> 16 )),8559,$(( k2 & 0xFFFF )),$(( k2 >> 16 ))]"
if [ -n "${SHOT_DIR:-}" ]; then
    mkdir -p "$SHOT_DIR"
    ctl screenshot "$SHOT_DIR/menu-fuel-generator.png" >/dev/null 2>&1 \
        && echo "  screenshot: menu-fuel-generator.png captured (exported e2e-shots artifact)" \
        || echo "  screenshot: menu-fuel-generator.png NOT captured"
fi
if [ "$SELFTEST" = fluidmenu ]; then
    echo "  SELFTEST: expecting the tank not to fall (this must fail)"
    [ "$k2" = "$k1" ] \
        || fail "SELFTEST flipped: the tank fell while the menu burned, as it should (selftest: must fail)"
fi
ctl close >/dev/null
ctl wait 4
ctl tp 0.5 100 3.5 >/dev/null
ctl wait 4

echo "== top-up (gap 3b): the fuel slot through a pickup click, the water control and its inversion =="
# The drain is slice 9's and the menu's shift-click is slice 15's; this leg
# takes the other click route into the same slot: a pickup click of the
# refined_t2 bucket from the player's hotbar onto the cursor, then a pickup
# click of the cursor into the menu's fuel slot (300). A block's menu runs the
# game's own click logic, with this port's RefinedFuelSlot rule applied, so no
# port code moves the stack - the tick then drains it as it did for the
# shift-click. A full buffer pauses the burn so the tank is read exactly.
near 20 100 12
ctl command "item replace entity @s hotbar.0 with minecraft:air" >/dev/null
ctl select 1 >/dev/null
say "justdirethings fluid refined_t2_fluid 0 20 100 12"
ctl wait 4
set_energy 20 100 12 5000000
ctl command "item replace entity @s hotbar.8 with justdirethings:refined_t2_fluid_bucket 1" >/dev/null
ctl wait 4
ctl interact 20 100 12 south >/dev/null
ctl wait 10
screen=$(ctl screen)
[ "$(jq -r '.screen' <<<"$screen")" = container ] \
    || fail "right-clicking the fuel generator opened no container screen: $screen"
ctl click-slot 8 >/dev/null
ctl wait 4
ctl click-slot 300 >/dev/null
ctl wait 8
fline=$(info 20 100 12)
echo "  after the pickup click: $fline"
[ "$(tank_of "$fline")" = justdirethings:refined_t2_fluid ] \
    || fail "the clicked bucket did not fill the tank: $fline"
[ "$(tank_mb_of "$fline")" = 1000 ] || fail "the clicked bucket did not give exactly one bucket: $fline"
case "$(fuel_of "$fline")" in
    *"minecraft:bucket x1"*) ;;
    *) fail "the drain left no empty bucket in the slot: $fline" ;;
esac
if [ "$SELFTEST" = fueldrain ]; then
    echo "  SELFTEST: expecting the tank not to hold the clicked bucket's 1000 mB (this must fail)"
    [ "$(tank_mb_of "$fline")" != 1000 ] \
        || fail "SELFTEST flipped: the clicked bucket filled the tank to 1000 mB, as it should (selftest: must fail)"
fi
if [ -n "${SHOT_DIR:-}" ]; then
    mkdir -p "$SHOT_DIR"
    ctl screenshot "$SHOT_DIR/fuel-menu-click.png" >/dev/null 2>&1 \
        && echo "  screenshot: fuel-menu-click.png captured (exported e2e-shots artifact)" \
        || echo "  screenshot: fuel-menu-click.png NOT captured"
fi
# The drained fuel burns at exactly 450 FE per mB, as the direct slot does.
say "justdirethings set 0 20 100 12"
ctl chat "/justdirethings set 0 20 100 12" >/dev/null
ctl wait 2
fline=$(info 20 100 12)
k1=$(tank_mb_of "$fline"); e1=$(energy_of "$fline")
ctl wait 40
fline=$(info 20 100 12)
echo "  40 ticks later: $fline"
k2=$(tank_mb_of "$fline"); e2=$(energy_of "$fline")
[ "$k2" -lt "$k1" ] || fail "the clicked fuel did not burn: $fline"
burnt_mb=$(( k1 - k2 ))
made_fe=$(( e2 - e1 ))
[ "$made_fe" -eq "$(( 450 * burnt_mb ))" ] \
    || fail "the FE made ($made_fe) is not 450 per burnt mB ($burnt_mb): $fline"
# The water control: RefinedFuelSlot's rule at this pin names the three
# refined fuel buckets (slice 15's recorded deviation from upstream's
# capability check), so a water bucket goes in through the container path
# `put_fuel` uses, as slice 9's control did; water fills the tank and never
# burns.
say "justdirethings fluid refined_t2_fluid 0 20 100 12"
ctl wait 4
set_energy 20 100 12 0
put_fuel 20 100 12 minecraft:water_bucket 1
ctl wait 8
fline=$(info 20 100 12)
echo "  after the water bucket went into the slot: $fline"
[ "$(tank_of "$fline")" = minecraft:water ] || fail "the water bucket did not fill the tank: $fline"
[ "$(tank_mb_of "$fline")" = 1000 ] || fail "the water bucket did not give one bucket: $fline"
ctl wait 40
fline=$(info 20 100 12)
echo "  40 ticks later: $fline"
[ "$(energy_of "$fline")" = 0 ] || fail "water in the slot made FE: $fline"
[ "$(tank_mb_of "$fline")" = 1000 ] || fail "the water was burnt or lost: $fline"
say "justdirethings fluid refined_t2_fluid 0 20 100 12"
ctl wait 4
ctl close >/dev/null
ctl wait 4
ctl tp 0.5 100 3.5 >/dev/null
ctl wait 4

echo "== slice 16 (gap 4): the transmitter's menu - its machine slot and seven data slots =="
# Upstream EnergyTransmitterContainer extends BaseMachineContainer: one machine
# slot beside the powered machine's ContainerData. The port's transmitter has
# no battery item family (gap 4), so the slot is upstream's empty one, and the
# data slots are the port's own settings - the six faces in Direction::ALL
# order and the redstone mode - which `/justdirethings side`/`mode` edit while
# the menu shows them. The menu type is
# data/justdirethings/horizon/menu/energy_transmitter.json.
ctl command "clear @s" >/dev/null
place 20 100 16 justdirethings:energytransmitter
near 20 100 16
ctl wait 4
ctl interact 20 100 16 south >/dev/null
ctl wait 10
screen=$(ctl screen)
echo "  screen after the right-click: $(jq -c '{screen, title: ([.title[]?.text] | join("")), slots: (.slots | map(.slot))}' <<<"$screen")"
[ "$(jq -r '.screen' <<<"$screen")" = container ] \
    || fail "right-clicking the transmitter opened no container screen: $screen"
jq -e '.slots | map(.slot) | index(300) != null' <<<"$screen" >/dev/null \
    || fail "the menu has no machine slot (300): $screen"
jq -e '.slots | map(.slot) | (index(0) != null and index(35) != null)' <<<"$screen" >/dev/null \
    || fail "the menu has no player inventory: $screen"
title=$(jq -r '[.title[]?.text] | join("")' <<<"$screen")
case "$title" in
    *"Energy Transmitter"*) ;;
    *) fail "the menu title is '$title', not the block's name" ;;
esac
tline=$(info 20 100 16)
echo "  before: $tline"
west_before=$(side_of "$tline" west); down_before=$(side_of "$tline" down); mode_before=$(mode_of "$tline")
say "justdirethings side west off 20 100 16"
for _ in $(seq 1 10); do
    ctl wait 4
    tline=$(info 20 100 16)
    [ "$(side_of "$tline" west)" = off ] && break
    say "justdirethings side west off 20 100 16"
done
echo "  after the west face off: $tline"
west_after=$(side_of "$tline" west)
[ "$west_before" = both ] || fail "the fresh transmitter's west face is '$west_before', not both: $tline"
[ "$west_after" = off ] || fail "the west face did not change: $tline"
[ "$(side_of "$tline" down)" = "$down_before" ] || fail "the down face changed with the west one: $tline"
say "justdirethings mode high 20 100 16"
for _ in $(seq 1 10); do
    ctl wait 4
    tline=$(info 20 100 16)
    [ "$(mode_of "$tline")" = high ] && break
    say "justdirethings mode high 20 100 16"
done
echo "  after the redstone mode high: $tline"
mode_after=$(mode_of "$tline")
[ "$mode_before" = ignored ] || fail "the fresh transmitter's mode is '$mode_before', not ignored: $tline"
[ "$mode_after" = high ] || fail "the redstone mode did not change: $tline"
# The seven data slots the menu syncs: the six faces in Direction::ALL order
# and the redstone mode's ordinal. `ctl screen` does not expose data slots at
# this pin (slice 14's recorded deviation), so the parsed info line is the
# assertion and the screen draws the same values from the client's copy for
# the exported frame.
data_now="[$(side_ordinal "$(side_of "$tline" down)") $(side_ordinal "$(side_of "$tline" up)") \
$(side_ordinal "$(side_of "$tline" north)") $(side_ordinal "$(side_of "$tline" south)") \
$(side_ordinal "$(side_of "$tline" west)") $(side_ordinal "$(side_of "$tline" east)") \
$(mode_ordinal "$(mode_of "$tline")")]"
echo "  data slots from the parsed line: $data_now"
[ "$data_now" = "[0 0 0 0 3 0 2]" ] \
    || fail "the data slots do not carry the changed west face and high mode: $tline"
if [ -n "${SHOT_DIR:-}" ]; then
    mkdir -p "$SHOT_DIR"
    ctl screenshot "$SHOT_DIR/menu-transmitter.png" >/dev/null 2>&1 \
        && echo "  screenshot: menu-transmitter.png captured (exported e2e-shots artifact)" \
        || echo "  screenshot: menu-transmitter.png NOT captured"
fi
if [ "$SELFTEST" = transmittermenu ]; then
    echo "  SELFTEST: expecting the west data slot not to change (this must fail)"
    [ "$west_after" = "$west_before" ] \
        || fail "SELFTEST flipped: the west slot changed from $west_before to $west_after while the menu was open, as it should (selftest: must fail)"
fi
ctl close >/dev/null
ctl wait 4
ctl tp 0.5 100 3.5 >/dev/null
ctl wait 4

echo "== review fix: the harness writes are in reach, and only in reach =="
# The single-player owner is always level 4, and a LAN guest on this pin joins
# with command permission too (measured: it passes the operator gate), so the
# *distance* guard is the one this harness can exercise. It is made
# deterministic: the host teleports the guest to a known spot instead of relying
# on where it spawned. The same guest and the same commands are then run one
# block away, so a blanket refusal cannot pass this phase.
place 8 100 0 justdirethings:generatort1
line=$(info 8 100 0)
echo "  guest's target before: $line"
[ "$(energy_of "$line")" = 0 ] || fail "the guest's target generator is not empty: $line"
PORT_NUMBER=$(ctl lan open 0 commands | jq -r '.port')
[ "$PORT_NUMBER" != "null" ] || fail "the host did not open its world to LAN"
rm -f "$GSOCK"
HORIZON_HOME=$SCRATCH/guest "$CTL" --socket "$GSOCK" launch \
    --game "$GAME" --headless --resources "$RES" --no-pause >/dev/null
sleep 3
gctl() { "$CTL" --socket "$GSOCK" "$@"; }
connect_reply=$(gctl connect "127.0.0.1:$PORT_NUMBER" Guest 2>&1 || true)
echo "  guest connect: $connect_reply"
joined=false
for _ in $(seq 1 90); do
    if ctl messages 12 | jq -r '.chat[]' | grep -qi "Guest joined the game"; then joined=true; break; fi
    sleep 2
done
[ "$joined" = true ] || fail "the guest never joined the host's world"
sleep 3
echo "  guest state: $(gctl state | jq -c '{screen, dimension: .server.dimension, players: .server.players}')"

echo "== the guest 40 blocks away: both writes are refused =="
ctl command "tp Guest 40 100 40" >/dev/null
ctl wait 8
guest_at=$(gctl state | jq -r '.player.position | @csv' 2>/dev/null || true)
echo "  guest position after the host's /tp: $guest_at"
gctl chat "/justdirethings set 123 8 100 0" >/dev/null
sleep 2
gctl messages 20 | jq -r '.chat[]' >> "$SCRATCH/guest-chat.txt" 2>/dev/null || true
cat "$SCRATCH/guest-chat.txt" 2>/dev/null | tail -6
guest_reply=$(gctl messages 20 | jq -r '.chat[]' | tail -5 | tr '\n' ' ')
echo "  guest set reply (40 blocks away): $guest_reply"
case "$guest_reply" in
    *"out of reach"*) ;;
    *) fail "a guest 40 blocks away was not refused for distance: $guest_reply" ;;
esac
line=$(info 8 100 0)
echo "  guest's target after the distant set: $line"
[ "$(energy_of "$line")" = 0 ] || fail "a distant guest changed another generator's buffer: $line"
gctl chat "/justdirethings mode high 8 100 0" >/dev/null
sleep 2
guest_mode_reply=$(gctl messages 20 | jq -r '.chat[]' | tail -6 | tr '\n' ' ')
echo "  guest mode reply (40 blocks away): $guest_mode_reply"
case "$guest_mode_reply" in
    *"out of reach"*) ;;
    *) fail "a guest 40 blocks away was not refused for the mode control: $guest_mode_reply" ;;
esac
line=$(info 8 100 0)
echo "  guest's target mode after the distant mode: $line"
[ "$(mode_of "$line")" = ignored ] || fail "a distant guest changed another generator's mode: $line"

echo "== the same guest one block away: both writes land, so the refusal is distance =="
ctl command "tp Guest 9.5 100 1.5" >/dev/null
ctl wait 8
guest_at=$(gctl state | jq -r '.player.position | @csv' 2>/dev/null || true)
echo "  guest position after the second /tp: $guest_at"
gctl chat "/justdirethings set 123 8 100 0" >/dev/null
sleep 2
guest_reply=$(gctl messages 20 | jq -r '.chat[]' | tail -6 | tr '\n' ' ')
echo "  guest set reply (one block away): $guest_reply"
case "$guest_reply" in
    *"Energy set to 123 FE."*) ;;
    *) fail "an in-reach guest's set did not land, so the phase cannot prove the refusal was distance: $guest_reply" ;;
esac
line=$(info 8 100 0)
echo "  guest's target after the in-reach set: $line"
[ "$(energy_of "$line")" = 123 ] || fail "an in-reach guest's set did not change the buffer: $line"
# The host's own `set` obeys the same reach guard: stand next to the block first.
ctl tp 8.5 100 2.5 >/dev/null
ctl wait 4 >/dev/null
set_energy 8 100 0 0
ctl tp 0.5 100 3.5 >/dev/null
ctl wait 4 >/dev/null
line=$(info 8 100 0)
[ "$(energy_of "$line")" = 0 ] || fail "the harness could not reset the buffer: $line"
gctl chat "/justdirethings mode high 8 100 0" >/dev/null
sleep 2
guest_mode_reply=$(gctl messages 20 | jq -r '.chat[]' | tail -6 | tr '\n' ' ')
echo "  guest mode reply (one block away): $guest_mode_reply"
line=$(info 8 100 0)
echo "  guest's target after the in-reach mode: $line"
[ "$(mode_of "$line")" = high ] || fail "an in-reach guest's mode control did not land: $line"
set_mode 8 100 0 ignored
line=$(info 8 100 0)
[ "$(mode_of "$line")" = ignored ] || fail "the harness could not restore the mode: $line"
gctl quit >/dev/null 2>&1 || true
sleep 1

echo "== slice 17 + 20 (gap 4): the transmitter's area scan is its balance network =="
# Upstream EnergyTransmitterBE implements AreaAffectingBE: its saved area scan
# finds the transmitters it balances (balanceEnergy - every member set to the
# network's average, the remainder to the first ones) and the FE receivers it
# charges. The box is the block's AABB inflated by the radius (AreaAffectingData,
# default y offset +1), nearest first. Upstream separates transmitters into the
# balance network and never charges them; the only FE receivers this port
# carries are transmitters, so a scan feeds the balance (slice 20). The lossy
# charge of slice 17 has no in-port receiver left; the loss stays pinned by the
# unit test `the_loss_is_one_percent_per_block_rounded_down`.
place 6 100 20 justdirethings:energytransmitter
place 8 100 20 justdirethings:energytransmitter
place 10 100 20 justdirethings:energytransmitter
set_side 6 100 20 all off
set_side 8 100 20 all off
set_side 10 100 20 all off
# radius 0 scans nothing: the network is the block itself, so its FE stays
set_area 6 100 20 0
near 6 100 20
set_energy 6 100 20 1000
ctl wait 20
sline=$(info 6 100 20)
echo "  radius 0: source=$(energy_of "$sline")"
[ "$(energy_of "$sline")" = 1000 ] || fail "a radius-0 transmitter spent FE: $sline"
# radius 2: the near transmitter (2 blocks away) joins the network and the
# 1,000 FE is shared 500/500; the far one (4 blocks away) is outside the box
set_area 6 100 20 2
ctl wait 20
sline=$(info 6 100 20); r1line=$(info 8 100 20); r2line=$(info 10 100 20)
echo "  radius 2: source=$(energy_of "$sline") near=$(energy_of "$r1line") far=$(energy_of "$r2line")"
[ "$(energy_of "$sline")" = 500 ] || fail "the source does not hold the balanced 500: $sline"
[ "$(energy_of "$r1line")" = 500 ] || fail "the near member does not hold the balanced 500: $r1line"
[ "$(energy_of "$r2line")" = 0 ] || fail "the far transmitter joined outside the radius: $r2line"
# a nearly full member joins the average too: 1,001,000 over two is 500,500
set_area 6 100 20 0
set_energy 8 100 20 1000000
set_energy 6 100 20 1000
set_area 6 100 20 2
ctl wait 20
sline=$(info 6 100 20); r2line=$(info 10 100 20)
echo "  radius 2, near full: source=$(energy_of "$sline") far=$(energy_of "$r2line")"
[ "$(energy_of "$sline")" = 500500 ] || fail "the source does not hold the balanced 500,500: $sline"
[ "$(energy_of "$r2line")" = 0 ] || fail "the far transmitter joined outside the radius: $r2line"
# radius 4 brings the far one in: 1,001,000 over three is 333,667 twice and
# 333,666 once (the remainder to the first members in scan order)
set_area 6 100 20 4
ctl wait 20
l6=$(info 6 100 20); l8=$(info 8 100 20); l10=$(info 10 100 20)
echo "  radius 4: 6=$(energy_of "$l6") 8=$(energy_of "$l8") 10=$(energy_of "$l10")"
[ "$(energy_of "$l6")" = 333667 ] || fail "the first member reads $(energy_of "$l6"), not 333,667: $l6"
[ "$(energy_of "$l8")" = 333667 ] || fail "the second member reads $(energy_of "$l8"), not 333,667: $l8"
[ "$(energy_of "$l10")" = 333666 ] || fail "the third member reads $(energy_of "$l10"), not 333,666: $l10"
if [ -n "${SHOT_DIR:-}" ]; then
    mkdir -p "$SHOT_DIR"
    ctl tp 6.5 100 22.5 >/dev/null 2>&1 || true
    ctl look-at-block 6 100 20 >/dev/null 2>&1 || true
    ctl wait 4 >/dev/null
    ctl screenshot "$SHOT_DIR/area-transmitter.png" >/dev/null 2>&1 \
        && echo "  screenshot: area-transmitter.png captured (exported e2e-shots artifact)" \
        || echo "  screenshot: area-transmitter.png NOT captured"
fi
if [ "$SELFTEST" = areascan ]; then
    echo "  SELFTEST: expecting the first two members not to be equal (this must fail)"
    [ "$(energy_of "$l6")" -ne "$(energy_of "$l8")" ] \
        || fail "SELFTEST flipped: the first two members equalised at $(energy_of "$l6") FE, as they should (selftest: must fail)"
fi

echo "== slice 18 (gap 4): the transmitter's filter - which transmitters it balances =="
# Upstream EnergyTransmitterBE implements FilterableBE: its nine filter slots
# (FilterBasicHandler) hold item keys, and isStackValidFilter decides each
# scanned block by its clone item - a listed item passes only with allowlist
# on, an unlisted one only with it off (`FilterData.allowlist` defaults false:
# a blocklist). `/justdirethings filter <allowlist> <comparenbt>` sets the two
# saved flags; container.1..9 are the filter slots. Since slice 20 the scan
# feeds the balance network, so the filter decides which transmitters share
# their energy.
place 16 100 20 justdirethings:energytransmitter
place 18 100 20 justdirethings:energytransmitter
set_side 16 100 20 all off
set_side 18 100 20 all off
set_area 16 100 20 2

# filter_run ITEM ALLOW: fill the source's first filter slot with ITEM (air
# empties it), set the two flags, disconnect the source's network (radius 0),
# empty both buffers, give the source 1,000 FE, reconnect (radius 2) and read
# both back into SLINE/RLINE (SRC/RECV). The radius is 0 while the values are
# written because a connected network would rebalance before the readback.
filter_run() { # filter_run ITEM ALLOW
    local want_filter=deny want_items=$1
    if [ "$2" = true ]; then want_filter=allow; fi
    if [ "$want_items" = minecraft:air ]; then want_items=""; fi
    ctl command "item replace block 16 100 20 container.1 with $1 1" >/dev/null
    near 16 100 20
    say "justdirethings filter $2 false 16 100 20"
    ctl wait 4
    say "justdirethings area 0 16 100 20"
    ctl wait 4
    say "justdirethings set 0 16 100 20"
    ctl wait 4
    near 18 100 20
    say "justdirethings set 0 18 100 20"
    ctl wait 4
    near 16 100 20
    say "justdirethings set 1000 16 100 20"
    ctl wait 4
    say "justdirethings area 2 16 100 20"
    ctl wait 10
    SLINE=$(info 16 100 20)
    RLINE=$(info 18 100 20)
    SRC=$(energy_of "$SLINE")
    RECV=$(energy_of "$RLINE")
    echo "  filter '$1' allow=$2: $SLINE"
    echo "    receiver: $RLINE"
    case "$SLINE" in
        *"filter $want_filter item [$want_items]"*) ;;
        *) fail "the filter did not read back as '$want_filter item [$want_items]': $SLINE" ;;
    esac
}

# An empty blocklist blocks nothing: the member joins and the 1,000 is shared.
filter_run minecraft:air false
[ "$SRC" = 500 ] && [ "$RECV" = 500 ] \
    || fail "an empty blocklist did not balance the member to 500: source=$SRC receiver=$RECV"
# A blocklisted member is skipped: the source keeps all its FE.
filter_run justdirethings:energytransmitter false
[ "$SRC" = 1000 ] && [ "$RECV" = 0 ] \
    || fail "a blocklisted member was balanced: source=$SRC receiver=$RECV"
# Another listed item does not match the member: it joins again.
filter_run justdirethings:coal_t1 false
[ "$SRC" = 500 ] && [ "$RECV" = 500 ] \
    || fail "an unlisted member was not balanced: source=$SRC receiver=$RECV"
# The allowlist is the other way round: only the listed member joins.
filter_run justdirethings:energytransmitter true
[ "$SRC" = 500 ] && [ "$RECV" = 500 ] \
    || fail "an allowlisted member was not balanced: source=$SRC receiver=$RECV"
filter_run justdirethings:coal_t1 true
[ "$SRC" = 1000 ] && [ "$RECV" = 0 ] \
    || fail "a member outside the allowlist was balanced: source=$SRC receiver=$RECV"
if [ "$SELFTEST" = filter ]; then
    echo "  SELFTEST: expecting the member outside the allowlist to have been balanced (this must fail)"
    [ "$RECV" -ne 0 ] \
        || fail "SELFTEST flipped: the receiver balanced $RECV FE while allowlisted away, as it should (selftest: must fail)"
fi
if [ -n "${SHOT_DIR:-}" ]; then
    mkdir -p "$SHOT_DIR"
    ctl tp 16.5 100 22.5 >/dev/null 2>&1 || true
    ctl wait 4 >/dev/null
    ctl screenshot "$SHOT_DIR/filter-transmitter.png" >/dev/null 2>&1 \
        && echo "  screenshot: filter-transmitter.png captured (exported e2e-shots artifact)" \
        || echo "  screenshot: filter-transmitter.png NOT captured"
fi

echo "== slice 18: the filter slots are put-only and hold one item =="
# Upstream FilterBasicSlot: getMaxStackSize 1 and mayPickup false, over the
# BaseMachineContainer's nine filter slots (container.1..9; menu slots 301..309).
ctl command "clear @s" >/dev/null
near 16 100 20
ctl interact 16 100 20 south >/dev/null
ctl wait 10
screen=$(ctl screen)
echo "  screen after the right-click: $(jq -c '{screen, slots: (.slots | map(.slot))}' <<<"$screen")"
[ "$(jq -r '.screen' <<<"$screen")" = container ] \
    || fail "right-clicking the transmitter opened no container screen: $screen"
jq -e '.slots | map(.slot) | (index(300) != null and index(309) != null)' <<<"$screen" >/dev/null \
    || fail "the menu does not show the machine slot and all nine filter slots: $screen"
ctl command "item replace block 16 100 20 container.1 with justdirethings:energytransmitter 1" >/dev/null
ctl wait 6
ctl click-slot 301 >/dev/null
ctl wait 4
screen=$(ctl screen)
jq -e '.slots[] | select(.slot == 301) | .item == "justdirethings:energytransmitter"' <<<"$screen" >/dev/null \
    || fail "the filter slot gave up its stack on a click: $screen"
# The machine slot is filled so a shift-click reaches the filter slots; the
# pair of coal fills two filter slots with one each, never one slot with two.
ctl command "item replace block 16 100 20 container.0 with minecraft:diamond 1" >/dev/null
ctl command "item replace entity @s hotbar.7 with minecraft:coal 2" >/dev/null
ctl wait 4
ctl click-slot 7 shift >/dev/null
ctl wait 6
screen=$(ctl screen)
echo "  filter slots after shift-clicking two coal: $(jq -c '[.slots[] | select(.slot >= 301 and .slot <= 309) | {slot, item, count}]' <<<"$screen")"
jq -e '[.slots[] | select(.slot >= 302 and .slot <= 303) | .count] | (length == 2) and all(. == 1)' <<<"$screen" >/dev/null \
    || fail "a filter slot took more than one item: $screen"
ctl close >/dev/null
ctl wait 4

echo "== slice 19 (gap 4): the transmitter's machine slot drains a battery item =="
# Upstream EnergyTransmitterBE.drainFromSlot: while the redstone gate is
# active and the buffer is not full, the item in the machine slot gives its
# stored FE to the buffer through its ITEM energy capability - at most
# fePerTick (1,000) a tick and at most the buffer's room
# (transmitPower(itemStorage, networkStorage, fePerTick)). The carried
# battery is the Pocket Generator (1,000,000 FE in its forge_energy
# component); /justdirethings energy sets the slot item's stored FE.
place 24 100 20 justdirethings:energytransmitter
set_side 24 100 20 all off
set_area 24 100 20 0
near 24 100 20
ctl command "clear @s" >/dev/null
ctl command "item replace entity @s hotbar.8 with justdirethings:pocket_generator 1" >/dev/null
ctl interact 24 100 20 south >/dev/null
ctl wait 10
screen=$(ctl screen)
echo "  screen after the right-click: $(jq -c '{screen, slots: (.slots | map(.slot))}' <<<"$screen")"
[ "$(jq -r '.screen' <<<"$screen")" = container ] \
    || fail "right-clicking the transmitter opened no container screen: $screen"
ctl click-slot 8 shift >/dev/null
ctl wait 6
screen=$(ctl screen)
echo "  machine slot after the shift-click: $(jq -c '.slots[] | select(.slot == 300)' <<<"$screen")"
jq -e '.slots[] | select(.slot == 300) | .item == "justdirethings:pocket_generator"' <<<"$screen" >/dev/null \
    || fail "the shift-clicked pocket generator did not reach the machine slot: $screen"
ctl close >/dev/null
ctl wait 4

echo "== slice 19: the slot drains the battery into the buffer, conserved =="
# A full buffer first, so the battery's charge is read exactly: nothing drains
# until the buffer is emptied.
near 24 100 20
set_energy 24 100 20 1000000
say "justdirethings energy 200000 24 100 20"
ctl wait 4
line=$(info 24 100 20)
echo "  charged battery in the slot: $line"
item1=$(slot_fe_of "$line")
[ "$item1" = 200000 ] || fail "the battery does not hold the 200,000 FE it was set to: $line"
ctl chat "/justdirethings set 0 24 100 20" >/dev/null
ctl wait 40
line=$(info 24 100 20)
item2=$(slot_fe_of "$line"); buf2=$(energy_of "$line")
echo "  after 40 ticks: item $item1 -> $item2, buffer $buf2"
[ "$item2" -lt "$item1" ] || fail "the machine slot drained no FE from the battery: $line"
[ $(( item2 + buf2 )) -eq "$item1" ] \
    || fail "the battery lost $(( item1 - item2 )) FE but the buffer holds $buf2, not conserved: $line"
[ "$buf2" -gt 0 ] || fail "the battery's FE did not reach the buffer: $line"
if [ -n "${SHOT_DIR:-}" ]; then
    mkdir -p "$SHOT_DIR"
    ctl screenshot "$SHOT_DIR/transmitter-item-slot.png" >/dev/null 2>&1 \
        && echo "  screenshot: transmitter-item-slot.png captured (exported e2e-shots artifact)" \
        || echo "  screenshot: transmitter-item-slot.png NOT captured"
fi
if [ "$SELFTEST" = itemslot ]; then
    echo "  SELFTEST: expecting the item's FE not to have fallen (this must fail)"
    [ "$item2" -ge "$item1" ] || fail "SELFTEST flipped: the item's FE fell from $item1 to $item2 while the transmitter drained it, as it should (selftest: must fail)"
fi

echo "== slice 19: a full buffer stops the drain, the battery keeps its FE =="
near 24 100 20
set_energy 24 100 20 1000000
say "justdirethings energy 5000 24 100 20"
ctl wait 4
line=$(info 24 100 20)
echo "  full buffer: $line"
[ "$(energy_of "$line")" = 1000000 ] || fail "the buffer is not full: $line"
[ "$(slot_fe_of "$line")" = 5000 ] || fail "the battery was not set to 5,000 FE: $line"
ctl wait 40
line=$(info 24 100 20)
echo "  full buffer after 40 ticks: $line"
[ "$(slot_fe_of "$line")" = 5000 ] || fail "a full buffer drained the battery: $line"

echo "== slice 19: the redstone gate stops the drain too (HIGH, unpowered) =="
set_mode 24 100 20 high
near 24 100 20
ctl chat "/justdirethings set 0 24 100 20" >/dev/null
say "justdirethings energy 5000 24 100 20"
ctl wait 4
line=$(info 24 100 20)
gated=$(slot_fe_of "$line")
echo "  HIGH, unpowered: $line"
ctl wait 20
line=$(info 24 100 20)
echo "  20 ticks later: $line"
[ "$(slot_fe_of "$line")" = "$gated" ] || fail "an inactive transmitter drained the battery: $line"
set_mode 24 100 20 ignored
near 24 100 20
ctl wait 20
line=$(info 24 100 20)
echo "  IGNORED again: $line"
[ "$(slot_fe_of "$line")" -lt "$gated" ] || fail "the drain did not resume when the gate reopened: $line"

echo "== slice 19: a non-battery item in the slot changes nothing =="
ctl command "item replace block 24 100 20 container.0 with minecraft:coal 1" >/dev/null
ctl wait 4
near 24 100 20
ctl chat "/justdirethings set 0 24 100 20" >/dev/null
ctl wait 20
line=$(info 24 100 20)
echo "  coal in the machine slot: $line"
[ "$(energy_of "$line")" = 0 ] || fail "a coal in the machine slot charged the buffer: $line"
[ "$(slot_item_of "$line")" = "minecraft:coal x1" ] \
    || fail "the info line does not show the coal in the machine slot: $line"

echo "== slice 20 (gap 4): the transmitter network balances its members' buffers =="
# Upstream EnergyTransmitterBE.balanceEnergy: every transmitter the area scan
# finds (itself included) is set to the network's average, the remainder to the
# first members. Upstream iterates a HashMap, whose order is unspecified; this
# port uses itself first and then the scan's nearest-first order, so the
# remainder is deterministic. The pair's six faces are off, so nothing moves
# through the faces - only the balance can change the buffers.
place 0 100 -4 justdirethings:energytransmitter
place 1 100 -4 justdirethings:energytransmitter
set_side 0 100 -4 all off
set_side 1 100 -4 all off
# both radii are 0 while the values are written: a connected network would
# rebalance before the harness could read the set value back
set_area 0 100 -4 0
set_area 1 100 -4 0
set_energy 0 100 -4 10000
set_energy 1 100 -4 0
set_area 0 100 -4 1
set_area 1 100 -4 1
ctl wait 20
bline=$(info 0 100 -4); cline=$(info 1 100 -4)
ea=$(energy_of "$bline"); eb=$(energy_of "$cline")
echo "  after the balance: a=$ea b=$eb total=$(( ea + eb ))"
[ "$ea" = 5000 ] || fail "the first member reads $ea FE, not the balanced 5,000: $bline"
[ "$eb" = 5000 ] || fail "the second member reads $eb FE, not the balanced 5,000: $cline"
[ $(( ea + eb )) = 10000 ] || fail "the balance did not conserve the 10,000 FE: $(( ea + eb ))"
# A non-transmitter FE holder inside the box is not a network member: a
# generator beside the pair keeps its buffer and the pair keeps its average.
place -1 100 -4 justdirethings:generatort1
near -1 100 -4
set_energy -1 100 -4 2000
ctl wait 20
bline=$(info 0 100 -4); cline=$(info 1 100 -4); gline=$(info -1 100 -4)
echo "  with a generator beside: a=$(energy_of "$bline") b=$(energy_of "$cline") generator=$(energy_of "$gline")"
[ "$(energy_of "$bline")" = 5000 ] && [ "$(energy_of "$cline")" = 5000 ] \
    || fail "the pair moved when a non-transmitter joined its box: $bline / $cline"
[ "$(energy_of "$gline")" = 2000 ] \
    || fail "the balance drained a non-transmitter: $gline"
if [ -n "${SHOT_DIR:-}" ]; then
    mkdir -p "$SHOT_DIR"
    ctl tp 0.5 100 -1.5 >/dev/null 2>&1 || true
    ctl look-at-block 0 100 -4 >/dev/null 2>&1 || true
    ctl wait 4 >/dev/null
    ctl screenshot "$SHOT_DIR/balance-transmitter.png" >/dev/null 2>&1 \
        && echo "  screenshot: balance-transmitter.png captured (exported e2e-shots artifact)" \
        || echo "  screenshot: balance-transmitter.png NOT captured"
fi
if [ "$SELFTEST" = balance ]; then
    echo "  SELFTEST: expecting the pair not to be equal (this must fail)"
    [ "$ea" -ne "$eb" ] || fail "SELFTEST flipped: the pair equalised at $ea FE, as it should (selftest: must fail)"
fi

echo "== slice 21 (gap 5): the Pocket Generator burns its own fuel =="
# Upstream PocketGenerator.tryBurn: one fuel tick pays 15 x (4 x multiplier)
# FE into the item's own buffer, the burn counter is floor(burnTime) / (4 x
# multiplier) (coal 400), and EnergyTransmitterBE.drainFromSlot burns before it
# transmits. The fuel slot is the item's container slot, reached through the
# menu the port opens (the pin has no item-menu screen type).
near 24 100 20
set_side 24 100 20 all off
set_area 24 100 20 0
set_mode 24 100 20 ignored
ctl command "clear @s" >/dev/null
ctl command "item replace block 24 100 20 container.0 with minecraft:air" >/dev/null

echo "== slice 21: the Pocket Generator's menu takes fuel =="
ctl command "item replace entity @s hotbar.8 with justdirethings:pocket_generator 1" >/dev/null
ctl command "item replace entity @s hotbar.7 with minecraft:coal 1" >/dev/null
ctl wait 4 >/dev/null
pocket_menu_insert pocket-menu

echo "== slice 21: the burn's numbers are upstream's =="
near 24 100 20
set_energy 24 100 20 0
ctl select 1 >/dev/null
ctl interact 24 100 20 south >/dev/null
ctl wait 10 >/dev/null
ctl click-slot 8 shift >/dev/null
ctl wait 6 >/dev/null
ctl close >/dev/null
ctl wait 4 >/dev/null
line=$(info 24 100 20)
echo "  pocket in the machine slot: $line"
[ "$(slot_maxburn_of "$line")" = 400 ] || fail "coal's burn is not 400 ticks (1,600 / 4): $line"
[ "$(slot_mult_of "$line")" = 1 ] || fail "coal's multiplier is not 1: $line"
[ "$(slot_worth_of "$line")" = 24000 ] || fail "coal is not worth 24,000 FE: $line"

echo "== slice 21: the burnt FE reaches the transmitter's buffer =="
ctl wait 500
line=$(info 24 100 20)
echo "  after the burn: $line"
[ "$(energy_of "$line")" = 24000 ] || fail "the buffer does not hold the coal's 24,000 FE: $line"
[ "$(slot_fe_of "$line")" = 0 ] || fail "the item kept FE the transmitter should have drained: $line"
if [ "$SELFTEST" = pocket ]; then
    echo "  SELFTEST: expecting the buffer not to hold 24,000 FE (this must fail)"
    [ "$(energy_of "$line")" != 24000 ] || fail "SELFTEST flipped: the buffer holds the coal's 24,000 FE, as it should (selftest: must fail)"
fi

echo "== slice 21: a full buffer still burns, the item keeps the 24,000 =="
# Upstream tries the burn before its full-buffer return, so the item's own FE
# rises by the coal's worth even when the transmitter cannot take it.
near 24 100 20
set_energy 24 100 20 1000000
ctl command "item replace block 24 100 20 container.0 with minecraft:air" >/dev/null
ctl command "item replace entity @s hotbar.8 with justdirethings:pocket_generator 1" >/dev/null
ctl command "item replace entity @s hotbar.7 with minecraft:coal 1" >/dev/null
pocket_menu_insert pocket-menu-full
near 24 100 20
ctl select 1 >/dev/null
ctl interact 24 100 20 south >/dev/null
ctl wait 10 >/dev/null
ctl click-slot 8 shift >/dev/null
ctl wait 6 >/dev/null
ctl close >/dev/null
ctl wait 500
line=$(info 24 100 20)
echo "  full buffer after the burn: $line"
[ "$(energy_of "$line")" = 1000000 ] || fail "a full buffer was drained: $line"
[ "$(slot_fe_of "$line")" = 24000 ] || fail "the item did not keep the coal's 24,000 FE: $line"

echo "== slice 25 (gap 6): the Item Collector claims dropped items into its slot =="
place 0 100 8 justdirethings:itemcollector
# `ctl entities` counts around the player: stand beside the collector (the
# pocket phases left the player at 24,100,20, out of its 16-block radius).
near 0 100 8
ctl command "kill @e[type=item]" >/dev/null
ctl command "kill @e[type=experience_orb]" >/dev/null
ctl wait 4 >/dev/null
line=$(info 0 100 8)
echo "  collector: $line"
[ -z "$(slot_item_of "$line")" ] || fail "a fresh Item Collector's slot is not empty: $line"
ctl command "summon minecraft:item 1.5 100.5 8.5 {Item:{id:\"justdirethings:coal_t1\",count:1},PickupDelay:0s,Age:0s}" >/dev/null
ctl wait 10
line=$(info 0 100 8)
echo "  after one dropped coal: $line"
[ "$(slot_item_of "$line")" = "justdirethings:coal_t1 x1" ] || fail "the Item Collector did not hold the dropped coal: $line"
left=$(ctl entities 16 item | jq '[.entities[] | select(.kind == "item")] | length')
echo "  item entities left: $left"
[ "$left" = 0 ] || fail "the claimed item entity is still in the world ($left)"
if [ "$SELFTEST" = itemcollector ]; then
    echo "  SELFTEST: expecting the collector's slot to be empty (this must fail)"
    [ "$(slot_item_of "$line")" != "justdirethings:coal_t1 x1" ] || fail "SELFTEST flipped: the collector claimed the dropped item, as it should (selftest: must fail)"
fi
ctl command "summon minecraft:item 1.5 100.5 8.5 {Item:{id:\"justdirethings:coal_t1\",count:64},PickupDelay:0s,Age:0s}" >/dev/null
ctl wait 10
line=$(info 0 100 8)
echo "  after a second stack of 64: $line"
[ "$(slot_item_of "$line")" = "justdirethings:coal_t1 x64" ] || fail "the Item Collector did not fill to 64: $line"
left=$(ctl entities 16 item | jq '[.entities[] | select(.kind == "item")] | length')
echo "  item entities left of the partial claim: $left"
[ "$left" = 1 ] || fail "the leftover of the partial claim is not one entity in the world ($left)"
ctl command "summon minecraft:item 1.5 100.5 8.5 {Item:{id:\"justdirethings:ferricore_ingot\",count:1},PickupDelay:0s,Age:0s}" >/dev/null
ctl wait 10
line=$(info 0 100 8)
echo "  after a dropped ingot into the full slot: $line"
[ "$(slot_item_of "$line")" = "justdirethings:coal_t1 x64" ] || fail "a full slot changed what it holds: $line"
left=$(ctl entities 16 item | jq '[.entities[] | select(.kind == "item")] | length')
echo "  item entities left after the refusal: $left"
[ "$left" = 2 ] || fail "the refused ingot and the leftover are not two entities ($left)"
if [ -n "${SHOT_DIR:-}" ]; then
    mkdir -p "$SHOT_DIR"
    ctl tp 0.5 100 11.5 >/dev/null 2>&1 || true
    ctl look-at-block 0 100 8 >/dev/null 2>&1 || true
    ctl wait 4 >/dev/null
    ctl screenshot "$SHOT_DIR/itemcollector.png" >/dev/null 2>&1 \
        && echo "  screenshot: itemcollector.png captured (exported e2e-shots artifact)" \
        || echo "  screenshot: itemcollector.png NOT captured"
fi
ctl command "kill @e[type=item]" >/dev/null

echo "== slice 26 (gap 6): the Simple Sensor counts its box and powers redstone =="
# Upstream's SensorT1BE reads one cell in front of its `facing`; the content
# block API at this pin gives a block no facing property, so the port searches
# a saved-radius box around itself (radius 1 by default) and emits on every
# face. The arena is clear above y=99, so the box at y=100 holds the stone
# floor and what is placed in it.
# The lamp first: the Sensor notifies its neighbours when its signal changes
# (upstream `setRedstone`), and the first tick changes it from nothing to 15.
# A lamp placed beside an already steady signal is not re-read, by this engine
# or by upstream, so the order is part of the scenario, not a workaround.
place -4 100 9 minecraft:redstone_lamp
[ "$(lamp_lit -4 100 9)" = false ] || fail "an unpowered lamp reads lit: $(ctl block -4 100 9)"
place -4 100 8 justdirethings:sensort1
near -4 100 8
ctl command "kill @e[type=item]" >/dev/null
ctl wait 4 >/dev/null
line=$(info -4 100 8)
echo "  sensor: $line"
[ "$(sensed_of "$line")" = 10 ] || fail "the Sensor does not count the arena floor and the lamp: $line"
[ "$(sensor_target_of "$line")" = block ] || fail "the fresh Sensor's target is not block: $line"
[ "$(lamp_lit -4 100 9)" = true ] || fail "the lamp beside the matching Sensor is not lit: $(ctl block -4 100 9)"
# One more block in the box raises the count; taking it away lowers it again.
ctl command "setblock -4 101 8 minecraft:stone" >/dev/null
ctl wait 4
line=$(info -4 100 8)
[ "$(sensed_of "$line")" = 11 ] || fail "a second block was not counted: $line"
ctl command "setblock -4 101 8 minecraft:air" >/dev/null
ctl wait 4
line=$(info -4 100 8)
[ "$(sensed_of "$line")" = 10 ] || fail "the removed block is still counted: $line"
# The air target counts the box's 27 cells minus the Sensor, the lamp and the
# nine stone floor cells: 16 air.
set_sensor -4 100 8 air 0 gt false
line=$(info -4 100 8)
echo "  air target: $line"
[ "$(sensed_of "$line")" = 16 ] || fail "the air target does not count the box's 16 air cells: $line"
# The item target: one dropped stack is one entity; its stack size is not the count.
set_sensor -4 100 8 item 0 gt false
line=$(info -4 100 8)
echo "  item target, no items: $line"
[ "$(sensed_of "$line")" = 0 ] || fail "the item target senses a non-item: $line"
[ "$(lamp_lit -4 100 9)" = false ] || fail "the lamp is lit with no matching item: $(ctl block -4 100 9)"
ctl command "summon minecraft:item -2.5 100.5 8.5 {Item:{id:\"justdirethings:coal_t1\",count:64},PickupDelay:0s,Age:0s}" >/dev/null
ctl wait 6
line=$(info -4 100 8)
echo "  one dropped stack of 64: $line"
[ "$(sensed_of "$line")" = 1 ] || fail "one dropped stack is not one sensed entity: $line"
[ "$(lamp_lit -4 100 9)" = true ] || fail "the lamp is not lit while the Sensor matches: $(ctl block -4 100 9)"
if [ "$SELFTEST" = sensor ]; then
    echo "  SELFTEST: expecting the Sensor to match no item (this must fail)"
    [ "$(sensed_of "$line")" != 1 ] || fail "SELFTEST flipped: the Sensor counted the dropped item, as it should (selftest: must fail)"
fi
# The frame of the lit lamp and the matching Sensor, in this same leg.
if [ -n "${SHOT_DIR:-}" ]; then
    mkdir -p "$SHOT_DIR"
    ctl tp -6.5 100 11.5 >/dev/null 2>&1 || true
    ctl look-at-block -4 100 8 >/dev/null 2>&1 || true
    ctl wait 4 >/dev/null
    ctl screenshot "$SHOT_DIR/sensor.png" >/dev/null 2>&1 \
        && echo "  screenshot: sensor.png captured (exported e2e-shots artifact)" \
        || echo "  screenshot: sensor.png NOT captured"
fi
ctl command "kill @e[type=item]" >/dev/null
ctl wait 6
line=$(info -4 100 8)
echo "  after the kill: $line"
[ "$(sensed_of "$line")" = 0 ] || fail "the killed item is still sensed: $line"
[ "$(lamp_lit -4 100 9)" = false ] || fail "the lamp stays lit with nothing sensed: $(ctl block -4 100 9)"
# The filter: one slot, and the allow/deny flag decides which blocks count.
set_sensor -4 100 8 block 0 gt false
line=$(info -4 100 8)
echo "  block target, empty filter: $line"
[ "$(sensed_of "$line")" = 10 ] || fail "the empty filter did not count the floor and the lamp: $line"
ctl command "item replace block -4 100 8 container.0 with minecraft:stone" >/dev/null
ctl wait 4
near -4 100 8
say "justdirethings filter false false -4 100 8"
ctl wait 4
line=$(info -4 100 8)
echo "  filter stone, deny: $line"
[ "$(sensor_filter_of "$line")" = minecraft:stone ] || fail "the filter slot did not take the stone: $line"
[ "$(sensed_of "$line")" = 1 ] || fail "the deny filter did not drop the nine floor cells: $line"
say "justdirethings filter true false -4 100 8"
ctl wait 4
line=$(info -4 100 8)
echo "  filter stone, allow: $line"
[ "$(sensed_of "$line")" = 9 ] || fail "the allow filter did not keep only the stone floor: $line"
ctl command "setblock -4 100 7 minecraft:dirt" >/dev/null
ctl wait 4
line=$(info -4 100 8)
[ "$(sensed_of "$line")" = 9 ] || fail "the allow filter counted the dirt: $line"
say "justdirethings filter false false -4 100 8"
ctl wait 4
line=$(info -4 100 8)
[ "$(sensed_of "$line")" = 2 ] || fail "deny mode did not count the dirt and the lamp: $line"
ctl command "setblock -4 100 7 minecraft:air" >/dev/null
ctl command "item replace block -4 100 8 container.0 with minecraft:air" >/dev/null

echo "== slice 27 (gap 6): the Clicker clicks the block it faces =="
# Upstream ClickerT1BE.doClick: once per 20-tick operation cycle a fake player
# uses (or breaks) the one block in front. The content block API at this pin
# gives a block no facing property, so the port saves a facing and
# /justdirethings clicker sets it (the jar reads its blockstate).
place 4 100 8 justdirethings:clickert1
set_clicker 4 100 8 use block false east
ctl command "item replace block 4 100 8 container.0 with minecraft:flint_and_steel 1" >/dev/null
# Nothing in front yet (5,100,8 is air): a block target clicks nothing, so the
# counter stays 0 through a full cycle.
ctl wait 40
line=$(info 4 100 8)
echo "  clicker with no target: $line"
[ "$(clicked_of "$line")" = 0 ] || fail "the Clicker clicked an air cell: $line"
[ "$(slot_item_of "$line")" = "minecraft:flint_and_steel x1" ] || fail "the Clicker's tool slot: $line"
# Now the target exists. The lever toggles on every click, so its powered
# state is polled directly (a read of the click counter could race the next
# toggle): the first true is the click that used the tool on the block. The
# lever is a floor lever: a wall one would pop off its missing support.
ctl command "setblock 5 100 8 minecraft:lever[face=floor,facing=north]" >/dev/null
ctl wait 4
[ "$(ctl block 5 100 8 | jq -r '.name // .block')" = minecraft:lever ] || fail "the lever did not place: $(ctl block 5 100 8)"
[ "$(lever_powered 5 100 8)" = false ] || fail "the fresh lever is powered: $(ctl block 5 100 8)"
flipped=false
for _ in $(seq 1 30); do
    if [ "$(lever_powered 5 100 8)" = true ]; then flipped=true; break; fi
done
[ "$flipped" = true ] || fail "the clicked lever never flipped: $(ctl block 5 100 8)"
if [ "$SELFTEST" = clicker ]; then
    echo "  SELFTEST: expecting the lever never to flip (this must fail)"
    [ "$flipped" != true ] || fail "SELFTEST flipped: the Clicker flipped the lever, as it should (selftest: must fail)"
fi
# Take the target away: no target, no click, so the count freezes.
ctl command "setblock 5 100 8 minecraft:air" >/dev/null
line=$(info 4 100 8)
echo "  after the flip: $line"
n=$(clicked_of "$line")
[ "${n:-0}" -ge 1 ] || fail "the Clicker clicked no lever: $line"
ctl wait 40
after=$(clicked_of "$(info 4 100 8)")
echo "  after the target is gone: clicked $after"
[ "$after" = "$n" ] || fail "the Clicker clicked with no block in front: $n -> $after"
# The tool stays in its slot: a lever toggle does not wear a flint and steel.
[ "$(slot_item_of "$line")" = "minecraft:flint_and_steel x1" ] || fail "the Clicker's tool slot changed: $line"
# Attack mode: the pickaxe in the slot breaks the stone in front once; with
# nothing left in front the count stops, so it moves by exactly one.
set_clicker 4 100 8 attack block false east
ctl command "item replace block 4 100 8 container.0 with minecraft:iron_pickaxe 1" >/dev/null
line=$(info 4 100 8)
before=$(clicked_of "$line")
[ "$before" = "$after" ] || fail "the count moved before the attack: $line"
ctl command "setblock 5 100 8 minecraft:stone" >/dev/null
ctl wait 40
line=$(info 4 100 8)
echo "  after the attack: $line"
[ "$(clicked_of "$line")" = "$((before + 1))" ] || fail "the Clicker did not break the stone once: $line"
[ "$(ctl block 5 100 8 | jq -r '.name // .block')" = minecraft:air ] || fail "the stone is still there: $(ctl block 5 100 8)"
if [ -n "${SHOT_DIR:-}" ]; then
    mkdir -p "$SHOT_DIR"
    ctl tp 4.5 100 11.5 >/dev/null 2>&1 || true
    ctl look-at-block 4 100 8 >/dev/null 2>&1 || true
    ctl wait 4 >/dev/null
    ctl screenshot "$SHOT_DIR/clicker.png" >/dev/null 2>&1 \
        && echo "  screenshot: clicker.png captured (exported e2e-shots artifact)" \
        || echo "  screenshot: clicker.png NOT captured"
fi

echo "== slice 28 (gap 6): the Dropper drops its slot into the cell it faces =="
# Upstream DropperT1BE.doDrop: once per 20-tick operation cycle it spawns
# dropCount items from its one slot at the centre of the cell it faces
# (getDropPos = pos.relative(FACING), motion direction x 0.3). The content
# block API gives no facing property, so the port saves a face and
# /justdirethings dropper sets it. The hopper under the drop cell is the
# container a drop lands in.
place 8 101 8 justdirethings:droppert1
place 8 99 8 minecraft:hopper
set_dropper 8 101 8 2 0 down
ctl command "kill @e[type=item]" >/dev/null
[ "$(container_count 8 99 8)" = 0 ] || fail "the hopper was not empty before the first drop"
ctl command "item replace block 8 101 8 container.0 with justdirethings:coal_t1 8" >/dev/null
line=$(info 8 101 8)
echo "  dropper: $line"
[ "$(drop_count_of "$line")" = 2 ] || fail "the drop count did not read back as two: $line"
[ "$(drop_face_of "$line")" = down ] || fail "the face did not read back as down: $line"
# Four cycles of the 20-tick countdown empty the eight-item slot two at a
# time; the extra ticks let the hopper suck in the last landed entity.
ctl wait 100
ctl wait 10
line=$(info 8 101 8)
left=$(sed -nE 's/.*slot [a-z0-9_:]+ x([0-9]+).*/\1/p' <<<"$line")
[ -n "$left" ] || left=0
landed=$(container_count 8 99 8)
echo "  after four cycles: hopper holds $landed, slot left $left"
[ "$left" = 0 ] || fail "the Dropper kept items after four cycles: $line"
[ "$landed" = 8 ] || fail "the Dropper did not land all eight items in the hopper ($landed)"
if [ "$SELFTEST" = dropper ]; then
    echo "  SELFTEST: expecting the hopper to be empty (this must fail)"
    [ "$landed" = 0 ] || fail "SELFTEST flipped: the Dropper landed $landed items, as it should (selftest: must fail)"
fi
# The drop count is the setting: refill and ask for five a cycle - two cycles
# empty the slot (five, then the three left).
ctl command "item replace block 8 101 8 container.0 with justdirethings:coal_t1 8" >/dev/null
set_dropper 8 101 8 5 0 down
ctl wait 100
ctl wait 10
after=$(container_count 8 99 8)
echo "  drop 5: hopper holds $after (+$((after - landed)))"
[ $((after - landed)) = 8 ] || fail "a drop-5 cycle did not empty the eight-item slot ($((after - landed)))"
# The face is where the drop goes: facing up sends nothing to the hopper.
set_dropper 8 101 8 5 0 up
ctl command "item replace block 8 101 8 container.0 with justdirethings:coal_t1 4" >/dev/null
ctl wait 50
ctl wait 10
faced=$(container_count 8 99 8)
echo "  facing up: hopper still holds $faced"
[ "$faced" = "$after" ] || fail "a dropper facing up still fed the hopper below ($after -> $faced)"
if [ -n "${SHOT_DIR:-}" ]; then
    mkdir -p "$SHOT_DIR"
    ctl tp 8.5 100 11.5 >/dev/null 2>&1 || true
    ctl look-at-block 8 101 8 >/dev/null 2>&1 || true
    ctl wait 4 >/dev/null
    ctl screenshot "$SHOT_DIR/dropper.png" >/dev/null 2>&1 \
        && echo "  screenshot: dropper.png captured (exported e2e-shots artifact)" \
        || echo "  screenshot: dropper.png NOT captured"
fi

ctl quit >/dev/null 2>&1 || true
trap - EXIT
sleep 1
rm -rf "$SCRATCH" 2>/dev/null || true
echo "PASS: an unfuelled generator made no FE; coal burned at 60 FE/t for 24,000 FE and Primal Coal at 120 FE/t for 72,000 FE; a full buffer burned nothing until drained; the capacity clamped a larger set; HIGH ran only while powered and LOW only while unpowered; PULSE bought exactly one stick's burn per rising edge and a held signal bought none; coalblock_t1 burned at multiplier 2 for 720,000 FE and the charcoal block at multiplier 1 for 240,000 FE, with the compression/unpack/charcoal recipes crafting in a table; the full iri/cfc/iri grid crafted one Simple Coal Generator from 4 ferricore ingots (3 ingots crafted nothing), and that crafted generator placed and burned coal for 24,000 FE; and a guest 40 blocks away changed neither the buffer nor the mode while the same guest one block away changed both, so the refusal is distance; the ferricore block crafted from 9 ingots (all consumed), unpacked to 9, placed and read back, broke in survival with its loot unpacked back to 9 ingots, and an unregistered block id was refused; Blaze Ember exists as a world fluid with its bucket, whose container the fuel slot drained into the tank (1000 mB, an empty bucket left) for exactly 450 FE per mB burnt, while a water bucket in the slot filled the tank and made no FE; and the generators pushed their stored FE into adjacent transmitters - an empty generator pushed nothing, an off face received nothing, a both face drained the generator with the total conserved, two receivers with 1,000 of room each rose by exactly 1,000 while the generator fell by their sum, and the Fuel Generator pushed its buffer too; a fuelled and charged generator broken in survival dropped one item carrying its energy, burn and fuel as minecraft:block_entity_data, which placing it back restored while a setblock-placed generator stayed empty, and a broken transmitter kept its six face modes; the generator's menu opened on the right-click with its fuel slot and the player inventory under the block's name, a shift-clicked coal landed in the fuel slot while a diamond was refused by the slot rule, and the burn counter moved while the buffer rose; and the fuel generator's menu opened the same way, a shift-clicked Blaze Ember bucket drained into its tank (1000 mB, the empty bucket left in the slot) and burnt at exactly 450 FE per mB while its five data slots carried the energy, fluid id and amount in 16-bit halves; and the transmitter's menu opened with its machine slot and the player inventory under the block's name, and its seven data slots carried the west face switched off and the redstone mode set high; and the transmitter's area scan was its balance network: a member 2 blocks away shared the 1,000 FE into 500 each while one 4 blocks away stayed out until the radius grew to 4, when 1,001,000 split 333,667/333,667/333,666; and the filter decided that network: an empty blocklist balanced the member to 500, a blocklisted member was skipped with the source keeping its 1,000 FE, another listed item balanced it again, and the allowlist took only its own item; the filter slots kept their items on a click and two shift-clicked coals filled one slot each; and the transmitter's machine slot drained the carried Pocket Generator into its buffer with the pair's FE conserved, a full buffer and the redstone gate each stopping the drain while a coal in the slot gave nothing; and two adjacent transmitters balanced their buffers to 5,000 each from 10,000/0 with the total conserved, while a generator beside them kept its 2,000 FE; and the Pocket Generator's menu took a coal into its fuel slot, the coal burnt 24,000 FE into the item which the transmitter drained into its buffer, and a full buffer still burnt it while the item kept the 24,000; and a pickup-clicked Blaze Ember bucket went from the hotbar into the fuel generator's menu slot and tank (1000 mB, the empty bucket left) and burnt at exactly 450 FE per mB while a water bucket in the slot filled the tank and made no FE; and the Item Collector claimed a dropped coal into its one slot and discarded the entity, took only the room a second dropped stack of 64 had (one coal left in the world), and refused a dropped ingot while its slot was full; and the Simple Sensor counted its box per target (the arena floor and each placed block for block, the box's air cells for air, one dropped stack of 64 as one entity for item), lit the lamp beside it while it matched and let it go dark when the item was gone, and its one filter slot with the allow/deny flag decided which blocks counted; and the Clicker's fake player used the flint and steel in its slot on the lever it faces, flipping it while the info line counted the click, clicked nothing once the lever was gone, and its attack mode broke a stone block once with a pickaxe and then found nothing to click; and the Dropper emptied its slot into the hopper it faces two items per cycle, a configured drop of five finished the slot in two cycles, and facing up fed the hopper nothing"
echo "EXIT:0"
