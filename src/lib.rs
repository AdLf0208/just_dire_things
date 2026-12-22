//! Just Dire Things for Horizon — slice 1: the Simple Coal Generator.
//!
//! One `impl Hooks` at the crate root is the whole mod. [`Hooks::register`]
//! declares the generator's block entity type held by its block, its one fuel
//! slot and its insert-only FE buffer; a [`BlockEntityPart`] answers that
//! entity's server tick (burn fuel, store FE); `register_commands` /
//! `run_mod_command` add the `/justdirethings info|set` harness command.
//!
//! The arithmetic — the buffer, the burn, the fuel boundary — is [`runtime`],
//! the pure module this port has carried since its `.hnmod` bundle, with its
//! tests (`cargo test` runs them without the game).
//!
//! Energy: the buffer is the mod block's `Capabilities.Energy.BLOCK` domain
//! (`DefaultCapabilitiesRegistrar::block_energy`), whose amount is the int
//! `energy` in the block entity's saved compound, as upstream's
//! `EnergyStorageNoReceive` keeps it. Upstream's generator cannot be filled
//! from outside (`canReceive()` is false), so nothing may insert; every face
//! may drain it.
//!
//! Fuel: the burn time is the engine's own `cooking_fuel` resolution
//! (`ItemsHost::item_burn_time`, the counterpart of `stack.getBurnTime(SMELTING)`),
//! so vanilla and modded fuels work without a table of our own. The fuel's own
//! speed multiplier is read from the item's declared `minecraft:cooking_fuel`
//! component (see the gaps in `notes.md`: the SDK has no resolved accessor for
//! it).
mod runtime;

use mod_api::{
    self, BlockDropsEvent, BlockEntityPart, BlockEntityTickEvent, BlockEntityTickReply,
    BlockEntityTicksEvent, BlockHit, BlockPart, ClientHost, Command, CommandArgumentValue,
    CommandInvocation, ComponentId, Compound, DimensionKey, Direction, ENERGY, EnergyHandler, Flow,
    Hand, Hooks, Host, HostSide, ITEM_ENERGY, InteractionResult, InventoryTickEvent,
    ItemComponentEnergy, ItemKey, ItemPart, LevelHost, LevelRef, MenuClickedEvent, MenuClosedEvent,
    MenuContainer, MenuPart, MenuRef, MenuReplace, MenuSlotPickupEvent, MenuSlotRulesEvent,
    ModContainer, ModEnergyBuffer, ModFluidTanks, NeighbourUpdate, OnBlockPlacedByEvent,
    PlayerAction, PlayerActionSetup, RegisterCommandsEvent, Registrar, RegistrationContext,
    RunModCommandEvent, Screen, ScreenDrawEvent, ScreenEvent, ServerHost, Tag, Text, UseItemEvent,
    UseItemOnEvent, fluid_util,
};
use mod_api::{
    FluidResource, FluidStack, HostTransaction, ITEM_FLUIDS, ItemPlace, ItemResource, ItemStack,
    ResourceHandler, Transaction, WorldFluid,
};
use runtime::{
    BUCKET_VOLUME, CAPACITY, ClickMode, ClickTarget, ClickerSettings, DropperSettings,
    FUEL_CAPACITY, FUEL_PUSH_PER_NEIGHBOUR, FilterEntry, FilterSettings, Fuel, FuelGenerator,
    Generator, Neighbour, OperationCooldown, POCKET_CAPACITY, PUSH_PER_NEIGHBOUR, Pocket,
    RedstoneControl, RedstoneMode, SenseTarget, SideMode, TANK_CAPACITY, TRANSMITTER_CAPACITY,
    TRANSMITTER_FE_PER_TICK, TRANSMITTER_MAX_RADIUS, Tank, Transmitter, balanced_network,
    clamp_energy, container_drain, drop_amount, drop_motion, drop_point, fuel_menu_amount,
    fuel_menu_data, menu_data, menu_energy, persists, push_out,
};
use std::collections::{HashMap, HashSet};
use std::sync::{Mutex, OnceLock};

/// The block this slice implements.
const GENERATOR: &str = "justdirethings:generatort1";
/// The block entity type this mod declares for it, in its own namespace.
const GENERATOR_TYPE: &str = "generatort1";
/// The fluid-burning generator (slice 8, gap 3).
const FUEL_GENERATOR: &str = "justdirethings:generatorfluidt1";
/// Its block entity type.
const FUEL_GENERATOR_TYPE: &str = "generatorfluidt1";
/// The Energy Transmitter (slice 11, gap 4): the block that moves FE between
/// its neighbours.
const TRANSMITTER: &str = "justdirethings:energytransmitter";
/// Its block entity type.
const TRANSMITTER_TYPE: &str = "energytransmitter";
/// The Item Collector (slice 25, gap 6).
const COLLECTOR: &str = "justdirethings:itemcollector";
/// Its block entity type.
const COLLECTOR_TYPE: &str = "itemcollector";
/// Its one item slot: the claim buffer.
const COLLECTOR_SLOT: usize = 0;
/// The blocks it searches each side by default. The jar's area is radius 0 at
/// the block it faces; the port cannot read a facing (no block property), so it
/// searches around itself and saves the radius.
const COLLECTOR_RADIUS: i32 = 1;
/// The jar's `AreaAffectingBE.maxRadius`.
const COLLECTOR_MAX_RADIUS: i32 = 5;
/// The Simple Sensor (slice 26, gap 6).
const SENSOR: &str = "justdirethings:sensort1";
/// Its block entity type.
const SENSOR_TYPE: &str = "sensort1";
/// Its one filter slot (upstream `ANYSIZE_FILTER_SLOTS = 1`).
const SENSOR_SLOT: usize = 0;
/// The blocks it searches each side by default: the jar reads the one cell it
/// faces, and with no facing property the port searches a box around itself.
const SENSOR_RADIUS: i32 = 1;
/// The jar's `AreaAffectingBE.maxRadius`.
const SENSOR_MAX_RADIUS: i32 = 5;
/// The Clicker (slice 27, gap 6).
const CLICKER: &str = "justdirethings:clickert1";
/// Its block entity type.
const CLICKER_TYPE: &str = "clickert1";
/// Its one machine slot: the tool the fake player clicks with (upstream
/// `MACHINE_SLOTS = 1`).
const CLICKER_SLOT: usize = 0;
/// The fake player's fixed UUID (upstream `BaseMachineBE.defaultFakePlayerUUID`,
/// `4191a6f5-37fe-45d9-8ba3-4549be778e54`) as its 128-bit value.
const CLICKER_UUID: u128 = 0x4191_a6f5_37fe_45d9_8ba3_4549_be77_8e54;
/// The fake player's name. Upstream's is `[JustDiresFakePlayer]` (21 chars),
/// which the pin's `fake_player` refuses: `lan::conn::valid_name` allows 1..=16
/// printable ASCII. The truncated form keeps upstream's shape.
const CLICKER_NAME: &str = "[JustDiresFake]";
/// The Dropper (slice 28, gap 6).
const DROPPER: &str = "justdirethings:droppert1";
/// Its block entity type.
const DROPPER_TYPE: &str = "droppert1";
/// Its one machine slot: the stack it drops (upstream `MACHINE_SLOTS = 1`).
const DROPPER_SLOT: usize = 0;
/// The fuel slot (upstream's `MACHINE_SLOTS = 1`).
const FUEL_SLOT: usize = 0;
/// The transmitter's filter slots (`FilterBasicHandler(9)`, the attachment
/// upstream's `BaseMachineContainer` adds after the machine slots).
const FILTER_SLOTS: usize = 9;
/// The Simple Coal Generator's menu type (slice 14, gap 2), declared in
/// `data/justdirethings/horizon/menu/generator_t1.json`: one fuel slot and the
/// four data slots upstream's `GeneratorT1BE.poweredMachineData` syncs.
const GENERATOR_MENU: &str = "justdirethings:generator_t1";
/// The Simple Fuel Generator's menu type (slice 15, gap 2), declared in
/// `data/justdirethings/horizon/menu/fuel_generator_t1.json`: one fuel slot and
/// the five data slots upstream syncs from `PoweredMachineContainerData` (the
/// energy pair) and `FluidContainerData` (the fluid id and the amount pair).
const FUEL_GENERATOR_MENU: &str = "justdirethings:fuel_generator_t1";
/// The Energy Transmitter's menu type (slice 16, gap 4), declared in
/// `data/justdirethings/horizon/menu/energy_transmitter.json`: upstream's one
/// machine slot and the port's seven data slots (the six faces in
/// `Direction::ALL` order, then the redstone mode).
const TRANSMITTER_MENU: &str = "justdirethings:energy_transmitter";
/// The component a fuel carries its own burn time and speed in.
const COOKING_FUEL: &str = "minecraft:cooking_fuel";
/// The vanilla component an item's own container slots live in (the game's
/// `ITEM_ITEMS` handler reads the same one for the pocket's fuel slot).
const CONTAINER: &str = "minecraft:container";
/// The key the game saves a mod block's fluid tanks under (`native_fluids.rs`).
const FLUIDS: &str = "fluids";
/// The Blaze Ember fuel fluid's bucket (slice 9, gap 3b): refined T2, the
/// first tier the Fuel Generator burns.
const REFINED_T2_BUCKET: &str = "justdirethings:refined_t2_fluid_bucket";
/// The Voidflame fuel fluid's bucket (slice 10): refined T3.
const REFINED_T3_BUCKET: &str = "justdirethings:refined_t3_fluid_bucket";
/// The Eclipse Ember fuel fluid's bucket (slice 10): refined T4.
const REFINED_T4_BUCKET: &str = "justdirethings:refined_t4_fluid_bucket";
/// The empty bucket a drained container leaves.
const EMPTY_BUCKET: &str = "minecraft:bucket";
/// The battery item the transmitter's machine slot drains (gap 4): upstream's
/// Pocket Generator, a 1,000,000 FE item buffer.
const POCKET_GENERATOR: &str = "justdirethings:pocket_generator";
/// The int component a pocket generator keeps its FE in (upstream
/// `JustDireDataComponents.FORGE_ENERGY`).
const POCKET_ENERGY: &str = "justdirethings:forge_energy";
/// The compound component a pocket generator keeps its burn in: upstream's
/// `POCKETGEN_COUNTER`, `POCKETGEN_MAXBURN` and `POCKETGEN_FUELMULT` item data
/// components, saved here as one compound.
const POCKET_BURN: &str = "justdirethings:pocket_burn";
/// The burn state's keys inside [`POCKET_BURN`].
const POCKET_COUNTER: &str = "counter";
const POCKET_MAXBURN: &str = "maxBurn";
const POCKET_FUELMULT: &str = "fuelMultiplier";
/// The rows of the pocket generator's menu (upstream's one fuel slot and the
/// player inventory, shown as a chest menu: the pin has no item-menu screen).
const POCKET_MENU_ROWS: u8 = 1;
/// The pocket menu's fuel slot, the item's container slot 0.
const POCKET_FUEL_SLOT: usize = 0;
/// What the status line answers where the block is not the generator.
const NO_BLOCK: &str = "No Just Dire Things block there.";
/// The vanilla component a broken machine's saved data rides on: what
/// `BlockItem.updateCustomBlockEntityTag` applies to the block entity it is
/// placed as.
const BLOCK_ENTITY_DATA: &str = "minecraft:block_entity_data";

/// The block items `block_drops` writes a machine's data to. That hook gets a
/// read-only level host with no item registry, so each key is resolved once in
/// `register` and read from here when the block breaks.
static GENERATOR_ITEM: OnceLock<ItemKey> = OnceLock::new();
static FUEL_GENERATOR_ITEM: OnceLock<ItemKey> = OnceLock::new();
static TRANSMITTER_ITEM: OnceLock<ItemKey> = OnceLock::new();
static COLLECTOR_ITEM: OnceLock<ItemKey> = OnceLock::new();
static SENSOR_ITEM: OnceLock<ItemKey> = OnceLock::new();
static CLICKER_ITEM: OnceLock<ItemKey> = OnceLock::new();
static DROPPER_ITEM: OnceLock<ItemKey> = OnceLock::new();

/// The pocket generator menus this mod opened, by (player, window): the pin's
/// `menu_clicked` moves nothing for a menu a mod opened, so the port executes
/// the click itself and must know which windows are its own.
static POCKET_MENUS: OnceLock<Mutex<HashSet<(u128, i32)>>> = OnceLock::new();

fn pocket_menus() -> &'static Mutex<HashSet<(u128, i32)>> {
    POCKET_MENUS.get_or_init(|| Mutex::new(HashSet::new()))
}

/// The generator's block entity behaviour: it ticks, and its tick burns.
struct GeneratorPart;

// A block entity Part is also the block's Part (the same type answers both), so
// the trait bound needs an implementation; every `BlockPart` method has its
// default here — this slice adds no block behaviour of its own.
#[mod_api::horizon_part]
impl BlockPart for GeneratorPart {}

#[mod_api::horizon_part]
impl BlockEntityPart for GeneratorPart {
    fn block_entity_ticks(&self, _: &dyn mod_api::Host, event: &mut BlockEntityTicksEvent<'_>) {
        event.ticks = true;
    }

    fn block_entity_tick(&self, host: &mut dyn ServerHost, event: &mut BlockEntityTickEvent<'_>) {
        let mut state = state_of(&event.entity.nbt);
        // Upstream `evaluateRedstone` runs before the machine's own tick: the
        // signal is sampled once a tick, and in `PULSE` mode a rising edge latches
        // one burn. A block-entity tick is not told its level, so the one in
        // place answers — the same read `actuallyadditions` makes at this pin.
        let powered =
            in_place_level(host).is_some_and(|level| level.has_neighbor_signal(&*host, event.pos));
        let control_before = state.redstone;
        state.redstone.sample(powered);
        let mut control = state.redstone;
        let mut slot = event.entity.items.get_mut(FUEL_SLOT).and_then(Option::take);
        let mut pulls = 0_u32;
        // The runtime pulls one fuel item at a time and consumes it as
        // upstream's `doBurn` does: one item, or the crafting remainder when
        // the stack runs out. It is called at most twice in a tick.
        let produced = state.tick(&mut || control.active(), || {
            let stack = slot.as_ref()?;
            let fuel = fuel_of(host, stack)?;
            let count = stack.count();
            let remainder = host.item_crafting_remainder(stack);
            pulls += 1;
            slot = if count > 1 {
                let mut kept = stack.clone();
                kept.set_count(count - 1).ok()?;
                Some(kept)
            } else {
                remainder
            };
            Some(fuel)
        });
        state.redstone = control;
        if let Some(entry) = event.entity.items.get_mut(FUEL_SLOT) {
            *entry = slot;
        }
        // Upstream `providePowerAdjacent` runs after the burn, every tick, and
        // is not redstone-gated: stored FE goes out to whatever neighbour takes
        // it, 10,000 offered per face (fePerTick x 10).
        let pushed = match in_place_level(host) {
            Some(level) => push_to_neighbours(
                host,
                level,
                event.pos,
                &mut state.energy,
                CAPACITY,
                PUSH_PER_NEIGHBOUR,
            ),
            None => 0,
        };
        store(&mut event.entity.nbt, &state);
        // The menu's four data slots (upstream `GeneratorT1BE.poweredMachineData`):
        // the energy in two 16-bit halves, then the burn's ticks left and its
        // full length. They are not saved; the tick recomputes them.
        let data = menu_data(state.energy, state.burn_remaining, state.max_burn);
        let data_changed = event.entity.data != data;
        event.entity.data = data.to_vec();
        // Nothing burnt, nothing pulled, nothing pushed, no redstone state
        // moved and no data slot changed: no payload to keep, so the chunk is
        // not dirtied (upstream's `setChanged` only runs when it changed). A
        // dropped falling edge would lose the signal level, and then the next
        // rising edge would not be one — hence `persists`.
        if !persists(produced, pulls, pushed, control_before, state.redstone) && !data_changed {
            *event.reply = BlockEntityTickReply::Unchanged;
        }
    }

    /// The menu's screen (`GeneratorT1Screen`'s shape): vanilla's panel with the
    /// fuel slot and the player inventory. The server asks this too, for the
    /// slots it hides, so a slot left out is not in the menu there either.
    fn screen(&self, _host: &dyn Host, event: &mut ScreenEvent<'_>) -> Option<Screen> {
        if event.block == GENERATOR {
            return Some(machine_screen());
        }
        None
    }

    /// Upstream's FE and burn readouts, drawn from the menu's synced data.
    fn screen_draw(&self, _host: &dyn ClientHost, event: &mut ScreenDrawEvent<'_>) {
        if event.block != GENERATOR {
            return;
        }
        let [x, y] = event.origin;
        let energy = menu_energy(event.data);
        let burn = event.data.get(2).copied().unwrap_or(0);
        let max_burn = event.data.get(3).copied().unwrap_or(0);
        let slot = |index: usize| event.data.get(index).copied().unwrap_or(0);
        let fe_line = format!("FE {energy}/{CAPACITY}");
        let burn_line = format!("Burn {burn}/{max_burn}");
        let data_line = format!("data [{} {} {} {}]", slot(0), slot(1), slot(2), slot(3));
        event.draw.text(&fe_line, [x + 8.0, y + 18.0], TEXT, false);
        event
            .draw
            .text(&burn_line, [x + 8.0, y + 28.0], TEXT, false);
        event
            .draw
            .text(&data_line, [x + 8.0, y + 38.0], TEXT, false);
        if max_burn > 0 {
            let height = 14.0 * (burn as f32 / max_burn as f32).clamp(0.0, 1.0);
            let bar = [x + 80.0, y + 30.0 + 14.0 - height, 12.0, height];
            event.draw.fill(bar, FLAME);
        }
    }
}

/// The screen's text colour (vanilla's dark grey label).
const TEXT: u32 = 0xFF40_4040;
/// The burn bar's colour.
const FLAME: u32 = 0xFFFF_6600;

/// The generator menu's behaviour: upstream's `FuelSlot` rule.
struct GeneratorMenuPart;

#[mod_api::horizon_part]
impl MenuPart for GeneratorMenuPart {
    /// Upstream `FuelSlot.mayPlace`: only an item with a burn time goes in
    /// the fuel slot. The tick refuses anything else anyway; the slot is what
    /// stops it entering. The part is scoped to this menu, so the menu's name
    /// needs no test here.
    fn menu_slot_rules(&self, host: &dyn Host, event: &mut MenuSlotRulesEvent<'_>) {
        if event.container == MenuContainer::Main && event.slot == FUEL_SLOT {
            let burn_time = host.item_burn_time(event.stack.item()).unwrap_or(0);
            event.may_place = burn_time > 0;
        }
    }
}

/// The fuel generator menu's behaviour: upstream's `RefinedFuelSlot` rule.
struct FuelGeneratorMenuPart;

#[mod_api::horizon_part]
impl MenuPart for FuelGeneratorMenuPart {
    /// Upstream `RefinedFuelSlot.mayPlace`: only a fuel container goes in the
    /// slot. The menu event carries the stack but no item-capability place, so
    /// the port names the refined fuel buckets it registers - the only
    /// `RefinedFuel` containers that exist in it.
    fn menu_slot_rules(&self, host: &dyn Host, event: &mut MenuSlotRulesEvent<'_>) {
        if event.container == MenuContainer::Main && event.slot == FUEL_SLOT {
            let id = event.stack.item().id(host);
            event.may_place =
                [REFINED_T2_BUCKET, REFINED_T3_BUCKET, REFINED_T4_BUCKET].contains(&id.as_str());
        }
    }
}

/// The transmitter menu's behaviour: upstream's `FilterBasicSlot` rules over
/// its nine filter slots.
struct TransmitterMenuPart;

/// Whether a container index is one of the transmitter's filter slots.
fn is_filter_slot(slot: usize) -> bool {
    (FUEL_SLOT + 1..=FUEL_SLOT + FILTER_SLOTS).contains(&slot)
}

#[mod_api::horizon_part]
impl MenuPart for TransmitterMenuPart {
    /// `FilterBasicSlot.getMaxStackSize`: one item per filter slot.
    fn menu_slot_rules(&self, _host: &dyn Host, event: &mut MenuSlotRulesEvent<'_>) {
        if event.container == MenuContainer::Main && is_filter_slot(event.slot) {
            event.max_stack = 1;
        }
    }

    /// `FilterBasicSlot.mayPickup`: a filter slot never gives its item back.
    fn menu_slot_pickup(&self, _host: &dyn Host, event: &mut MenuSlotPickupEvent<'_>) {
        if event.container == MenuContainer::Main && is_filter_slot(event.slot) {
            event.may_pickup = false;
        }
    }
}

/// A machine's screen: vanilla's 176x166 panel, the fuel slot at the menu's
/// slot 0 and the player inventory where vanilla puts it.
fn machine_screen() -> Screen {
    Screen {
        width: 176.0,
        height: 166.0,
        slots: vec![Some([80.0, 20.0])],
        inventory_x: 8.0,
        inventory_y: 84.0,
        ..Screen::default()
    }
}

/// The transmitter's screen: vanilla's panel, upstream's machine slot, the nine
/// filter slots in `BaseMachineContainer.addFilterSlots`' row (x 8, y 54, 18
/// apart) and the player inventory where vanilla puts it.
fn transmitter_screen() -> Screen {
    Screen {
        width: 176.0,
        height: 166.0,
        slots: std::iter::once(Some([80.0, 20.0]))
            .chain((0..FILTER_SLOTS).map(|index| Some([8.0 + index as f32 * 18.0, 54.0])))
            .collect(),
        inventory_x: 8.0,
        inventory_y: 84.0,
        ..Screen::default()
    }
}

/// A right-click on one of this mod's machines opens its menu
/// (`Player.open_menu`), the route a mod block's menu takes at this pin: the
/// block's own class is no container, so nothing opens it by default. Both
/// sides cancel the click, so the held item is not used behind the menu.
fn open_machine_menu(
    host: mod_api::HostSide<'_>,
    event: &mut mod_api::RightClickBlockEvent<'_>,
) -> Flow {
    let empty_hand = event.click.hand == mod_api::Hand::Main && event.click.stack.is_none();
    if event.cancelled || !empty_hand {
        // A held item keeps its own use (placing, buckets): only the empty
        // hand opens the menu, so a sneak-place against the block still works.
        return Flow::Continue;
    }
    let click = event.click;
    match host {
        mod_api::HostSide::Server(server) => {
            let Some(level) = server.level(server.dimension()) else {
                return Flow::Continue;
            };
            let Some(block) = level.block(&*server, click.pos) else {
                return Flow::Continue;
            };
            if !is_machine(&block.id(&*server)) {
                return Flow::Continue;
            }
            let Some(entity) = server.block_entity(level, click.pos) else {
                return Flow::Continue;
            };
            let Some(player) = server.player(click.player) else {
                return Flow::Continue;
            };
            if !player.open_menu(server, entity).unwrap_or(false) {
                return Flow::Continue;
            }
        }
        mod_api::HostSide::Client(client) => {
            let Some(level) = client.level(client.dimension()) else {
                return Flow::Continue;
            };
            let Some(block) = level.block(&*client, click.pos) else {
                return Flow::Continue;
            };
            if !is_machine(&block.id(&*client)) {
                return Flow::Continue;
            }
        }
    }
    *event.cancellation_result = InteractionResult::Success;
    Flow::Cancel
}

/// Whether `id` is one of the blocks this mod gives a menu.
fn is_machine(id: &str) -> bool {
    id == GENERATOR || id == FUEL_GENERATOR || id == TRANSMITTER
}

/// The Fuel Generator's block behaviour: a bucket clicked on it moves fluid
/// into or out of its tank. It is a separate Part because a block hook is
/// dispatched to the parts attached to the *block*; a block entity Part only
/// answers block entity hooks.
struct FuelGeneratorBlock;

#[mod_api::horizon_part]
impl BlockPart for FuelGeneratorBlock {
    fn use_item_on(
        &self,
        host: &mut dyn ServerHost,
        event: &mut UseItemOnEvent<'_>,
    ) -> Option<InteractionResult> {
        // Upstream `GeneratorFluidT1.useItemOn`: a fluid container in hand
        // fills the tank or is filled from it, through the block's fluid
        // capability. The helper is NeoForge's `FluidUtil.interactWithFluidHandler`.
        let click = event.click;
        let player = host.player(click.player)?;
        let level = player.level(host)?;
        let side = Direction::ALL
            .into_iter()
            .find(|direction| direction.normal() == click.hit.face);
        fluid_util::interact_with_fluid_handler(host, player, click.hand, level, click.pos, side)
            .then_some(InteractionResult::Success)
    }
}

/// The Fuel Generator's block entity: its tick burns the tank's fuel a mB at a
/// time.
struct FuelGeneratorPart;

#[mod_api::horizon_part]
impl BlockPart for FuelGeneratorPart {}

#[mod_api::horizon_part]
impl BlockEntityPart for FuelGeneratorPart {
    fn block_entity_ticks(&self, _: &dyn mod_api::Host, event: &mut BlockEntityTicksEvent<'_>) {
        event.ticks = true;
    }

    fn block_entity_tick(&self, host: &mut dyn ServerHost, event: &mut BlockEntityTickEvent<'_>) {
        let mut state = fuel_state_of(&event.entity.nbt);
        let powered =
            in_place_level(host).is_some_and(|level| level.has_neighbor_signal(&*host, event.pos));
        let control_before = state.redstone;
        state.redstone.sample(powered);
        let mut control = state.redstone;
        // Upstream `handleItemStack()` runs before `doGenerate()`: a fluid
        // container in the fuel slot empties into the tank first, and what it
        // leaves goes back to the slot.
        let (slot, drained) = match event.entity.items.get_mut(FUEL_SLOT).and_then(Option::take) {
            Some(stack) => match drain_fuel_container(host, &stack, &state.tank) {
                Some((changed, fluid, moved)) => {
                    state.tank.insert(&fluid, moved);
                    (Some(changed), moved)
                }
                None => (Some(stack), 0),
            },
            None => (None, 0),
        };
        if let Some(entry) = event.entity.items.get_mut(FUEL_SLOT) {
            *entry = slot;
        }
        // Upstream `doGenerate` asks the gate once a tick (unlike the coal
        // generator, which asks it again for the boundary top-up).
        let produced = state.tick(control.active());
        state.redstone = control;
        // The Fuel Generator pushes too (`providePowerAdjacent` with
        // `getFEOutputPerTick()` = 5,000, so 50,000 per face).
        let pushed = match in_place_level(host) {
            Some(level) => push_to_neighbours(
                host,
                level,
                event.pos,
                &mut state.energy,
                FUEL_CAPACITY,
                FUEL_PUSH_PER_NEIGHBOUR,
            ),
            None => 0,
        };
        store_fuel(&mut event.entity.nbt, &state);
        // The menu's five data slots (upstream `PoweredMachineContainerData`
        // plus `FluidContainerData`): the energy in two 16-bit halves, the
        // tank's fluid id and the amount in two halves. They are not saved;
        // the tick recomputes them.
        let data = fuel_menu_data(state.energy, &state.tank);
        let data_changed = event.entity.data != data;
        event.entity.data = data.to_vec();
        // Nothing burnt, no container moved, nothing pushed, no redstone
        // state changed and no data slot changed: no payload to keep.
        if produced == 0
            && drained == 0
            && pushed == 0
            && control_before == state.redstone
            && !data_changed
        {
            *event.reply = BlockEntityTickReply::Unchanged;
        }
    }

    /// The menu's screen (upstream `GeneratorFluidT1Screen`): vanilla's panel
    /// with the fuel slot and the player inventory, the title drawn by the
    /// engine.
    fn screen(&self, _host: &dyn Host, event: &mut ScreenEvent<'_>) -> Option<Screen> {
        if event.block == FUEL_GENERATOR {
            return Some(machine_screen());
        }
        None
    }

    /// Upstream's FE and tank readouts, drawn from the menu's synced data.
    fn screen_draw(&self, _host: &dyn ClientHost, event: &mut ScreenDrawEvent<'_>) {
        if event.block != FUEL_GENERATOR {
            return;
        }
        let [x, y] = event.origin;
        let energy = menu_energy(event.data);
        let amount = fuel_menu_amount(event.data);
        let fluid = event.data.get(2).copied().unwrap_or(0);
        let fe_line = format!("FE {energy}/{FUEL_CAPACITY}");
        let tank_line = format!("Tank #{fluid} {amount}/{TANK_CAPACITY}");
        let data_line = format!("data {:?}", event.data);
        event.draw.text(&fe_line, [x + 8.0, y + 18.0], TEXT, false);
        event
            .draw
            .text(&tank_line, [x + 8.0, y + 28.0], TEXT, false);
        event
            .draw
            .text(&data_line, [x + 8.0, y + 38.0], TEXT, false);
    }
}

/// The Energy Transmitter's block entity: its tick moves FE through its faces.
struct EnergyTransmitterPart;

#[mod_api::horizon_part]
impl BlockPart for EnergyTransmitterPart {}

#[mod_api::horizon_part]
impl BlockEntityPart for EnergyTransmitterPart {
    fn block_entity_ticks(&self, _: &dyn mod_api::Host, event: &mut BlockEntityTicksEvent<'_>) {
        event.ticks = true;
    }

    fn block_entity_tick(&self, host: &mut dyn ServerHost, event: &mut BlockEntityTickEvent<'_>) {
        let mut state = transmitter_state_of(&event.entity.nbt);
        // Upstream `evaluateRedstone` runs before the machine's tick: the same
        // four modes as the generators gate the transfer.
        let powered =
            in_place_level(host).is_some_and(|level| level.has_neighbor_signal(&*host, event.pos));
        let control_before = state.redstone;
        state.redstone.sample(powered);
        let mut control = state.redstone;
        let active = control.active();
        state.redstone = control;
        // The filter's item list is the container's nine filter slots; the
        // scan reads it once a tick (upstream caches it until the filter or
        // its flags change).
        let entries = filter_entries(&*host, &event.entity.items);
        // Upstream tickServer: while the gate is active, `drainFromSlot()` runs
        // before `providePower()`, so the slot's FE can leave through the faces
        // in the same tick.
        let mut moved = 0;
        if active {
            if let Some(slot) = event.entity.items.get_mut(FUEL_SLOT) {
                moved += drain_machine_slot(host, &mut state, slot);
            }
            if let Some(level) = in_place_level(host) {
                moved += move_through_faces(host, level, event.pos, &mut state);
                moved += charge_area(host, level, event.pos, &mut state, &entries);
                moved += balance_network(host, level, event.pos, &mut state, &entries);
            }
        }
        store_transmitter(&mut event.entity.nbt, &state);
        // The menu's seven data slots: the six faces in Direction::ALL order
        // and the redstone mode, so `/justdirethings side`/`mode` show up in the
        // open menu (the engine broadcasts a changed data slot). Not saved; the
        // tick recomputes them.
        let data = state.menu_data();
        let data_changed = event.entity.data != data;
        event.entity.data = data.to_vec();
        if moved == 0 && control_before == state.redstone && !data_changed {
            *event.reply = BlockEntityTickReply::Unchanged;
        }
    }

    /// The menu's screen: vanilla's panel with the machine slot and the player
    /// inventory (upstream's `EnergyTransmitterScreen` over the same
    /// `BaseMachineScreen` panel).
    fn screen(&self, _host: &dyn Host, event: &mut ScreenEvent<'_>) -> Option<Screen> {
        if event.block == TRANSMITTER {
            return Some(transmitter_screen());
        }
        None
    }

    /// The port's settings readouts, drawn from the menu's synced data: each
    /// face's mode, the redstone mode and the raw data values.
    fn screen_draw(&self, _host: &dyn ClientHost, event: &mut ScreenDrawEvent<'_>) {
        if event.block != TRANSMITTER {
            return;
        }
        let [x, y] = event.origin;
        let face = |index: usize| {
            SideMode::from_ordinal(event.data.get(index).copied().unwrap_or(0)).name()
        };
        let mode = RedstoneMode::from_ordinal(event.data.get(6).copied().unwrap_or(0));
        let faces_line = format!(
            "Faces down={} up={} north={} south={} west={} east={}",
            face(0),
            face(1),
            face(2),
            face(3),
            face(4),
            face(5)
        );
        let mode_line = format!("Mode {}", mode.name());
        let data_line = format!("data {:?}", event.data);
        event
            .draw
            .text(&faces_line, [x + 8.0, y + 18.0], TEXT, false);
        event
            .draw
            .text(&mode_line, [x + 8.0, y + 28.0], TEXT, false);
        event
            .draw
            .text(&data_line, [x + 8.0, y + 38.0], TEXT, false);
    }
}

/// The Item Collector (slice 25, gap 6): a one-slot claim buffer filled from the
/// dropped items around it. Upstream's `ItemCollectorBE.findItemsAndStore` pulls
/// `ItemEntity`s from its area and inserts them into the inventory it faces;
/// the content block API at this pin gives a block no `facing` property, so
/// this slice keeps the claimed stack in the collector's own slot (reachable
/// from every face) and records the attached-inventory push as a gap.
struct CollectorPart;

#[mod_api::horizon_part]
impl BlockPart for CollectorPart {}

#[mod_api::horizon_part]
impl BlockEntityPart for CollectorPart {
    fn block_entity_ticks(&self, _: &dyn mod_api::Host, event: &mut BlockEntityTicksEvent<'_>) {
        event.ticks = true;
    }

    fn block_entity_tick(&self, host: &mut dyn ServerHost, event: &mut BlockEntityTickEvent<'_>) {
        let Some(level) = in_place_level(host) else {
            return;
        };
        let (min, max) = runtime::search_box(event.pos, collector_radius(&event.entity.nbt));
        let Some(entities) = level.entities_in(&*host, min, max) else {
            return;
        };
        let mut claimed = 0;
        for entity in entities {
            let Some(item) = host.item_entity(entity) else {
                continue;
            };
            let Some(stack) = item.stack(&*host) else {
                continue;
            };
            let count = stack.count() as i32;
            if count == 0 {
                continue;
            }
            let current = event
                .entity
                .items
                .get(COLLECTOR_SLOT)
                .and_then(Option::as_ref)
                .cloned();
            let same = current
                .as_ref()
                .is_some_and(|held| held.is_stackable_with(&stack));
            let taken = runtime::claimable(
                current.as_ref().map(|held| held.count() as i32),
                same,
                count,
                stack_limit(&*host, &stack) as i32,
            );
            if taken == 0 {
                continue;
            }
            let updated = match current {
                Some(mut held) => {
                    if held.set_count(held.count() + taken as u32).is_err() {
                        continue;
                    }
                    held
                }
                None => {
                    let mut fresh = stack.clone();
                    if fresh.set_count(taken as u32).is_err() {
                        continue;
                    }
                    fresh
                }
            };
            let Some(entry) = event.entity.items.get_mut(COLLECTOR_SLOT) else {
                continue;
            };
            *entry = Some(updated);
            claimed += taken;
            if taken == count {
                entity.discard(&mut *host);
            } else if let Some(left) = stack.shrink(taken as u32) {
                let _ = item.set_stack(&mut *host, left);
            }
        }
        if claimed == 0 {
            *event.reply = BlockEntityTickReply::Unchanged;
        }
    }
}

/// The collector's saved area radius (`xRadiusDouble` etc. in the jar; one int
/// here), clamped to the jar's 0..=5 and 1 when the save has none.
fn collector_radius(nbt: &Compound) -> i32 {
    match tag_of(nbt, "radius") {
        Some(Tag::Int(radius)) => (*radius).clamp(0, COLLECTOR_MAX_RADIUS),
        _ => COLLECTOR_RADIUS,
    }
}

/// The item's stack limit: its `minecraft:max_stack_size` component, or 64 when
/// the item has none.
fn stack_limit(host: &dyn Host, stack: &mod_api::ItemStack) -> u32 {
    let id = ComponentId::new("minecraft:max_stack_size").expect("a component id");
    match ItemResource::of(stack).value(host, &id) {
        Some(Tag::Int(limit)) => u32::try_from(limit).unwrap_or(1),
        _ => 64,
    }
}

/// The Simple Sensor (slice 26, gap 6): one filter slot and a box scan whose
/// redstone answer its block part mirrors. Upstream's `SensorT1BE` reads the
/// one cell its `facing` points at; the content block API at this pin gives a
/// block no facing property, so the port searches a saved-radius box around
/// itself and emits on every face (recorded deviation).
struct SensorPart;

/// The Sensor's block-level redstone answers (`is_signal_source`,
/// `block_signal`). A separate Part from [`SensorPart`]: the game refuses one
/// Part type attached to the same block twice ("SensorPart is attached to
/// justdirethings:sensort1 twice"), and one is registered on the block while
/// the other is on its block entity type.
struct SensorSignalPart;

/// What a Sensor gives a redstone reader on one face: the weak signal every
/// block reads, and the strong (direct) one a repeater or piston takes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct SensorSignal {
    weak: i32,
    direct: i32,
}

/// One position's mirrored signal, keyed by level id and block position.
type SensorSignalKey = (String, [i32; 3]);

/// The signal table: a `block_signal` part is told only the level, position
/// and state, so the signal its block entity computed rides here (the pattern
/// `ironfurnaces` uses). An entry is rewritten every tick and read only for a
/// state that is this block's.
fn sensor_signals() -> &'static Mutex<HashMap<SensorSignalKey, SensorSignal>> {
    static SIGNALS: OnceLock<Mutex<HashMap<SensorSignalKey, SensorSignal>>> = OnceLock::new();
    SIGNALS.get_or_init(|| Mutex::new(HashMap::new()))
}

/// The mirrored signal at `pos` in `dimension`; 0 where no Sensor ticked there.
fn signal_at(dimension: &str, pos: [i32; 3]) -> SensorSignal {
    sensor_signals()
        .lock()
        .expect("the sensor signal table is held for one short step")
        .get(&(dimension.to_owned(), pos))
        .copied()
        .unwrap_or_default()
}

/// Mirror one Sensor's signal; true when it changed.
fn set_signal(dimension: &str, pos: [i32; 3], signal: SensorSignal) -> bool {
    let previous = sensor_signals()
        .lock()
        .expect("the sensor signal table is held for one short step")
        .insert((dimension.to_owned(), pos), signal);
    previous != Some(signal)
}

/// The Sensor's saved settings and last count: upstream `SensorT1BE`'s
/// `senseTarget`, `strongSignal`, `senseAmount` and `equality`, its
/// `FilterData.allowlist`, the `sensed` count the info line reads (the port's)
/// and the port's `radius` (the area stand-in for the unexpressible `facing`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct SensorSettings {
    target: SenseTarget,
    amount: i32,
    equality: i32,
    strong: bool,
    allowlist: bool,
    radius: i32,
    sensed: i32,
}

impl SensorSettings {
    /// Clamp what was read back from a save into a valid state.
    fn normalise(&mut self) {
        self.amount = self.amount.max(0);
        self.equality = self.equality.clamp(0, 2);
        self.radius = self.radius.clamp(0, SENSOR_MAX_RADIUS);
        self.sensed = self.sensed.max(0);
    }

    /// Whether they are not a fresh Sensor's (upstream `isDefaultSettings`).
    fn carries_settings(&self) -> bool {
        self.target != SenseTarget::default()
            || self.strong
            || self.amount != 0
            || self.equality != 0
    }
}

fn sensor_settings_of(nbt: &Compound) -> SensorSettings {
    let mut settings = SensorSettings {
        target: SenseTarget::from_ordinal(read_int(nbt, "senseTarget")),
        amount: read_int(nbt, "senseAmount"),
        equality: read_int(nbt, "equality"),
        strong: read_bool(nbt, "strongSignal"),
        allowlist: read_bool(nbt, "allowlist"),
        radius: match tag_of(nbt, "radius") {
            Some(Tag::Int(radius)) => *radius,
            _ => SENSOR_RADIUS,
        },
        sensed: read_int(nbt, "sensed"),
    };
    settings.normalise();
    settings
}

fn store_sensor(nbt: &mut Compound, settings: &SensorSettings) {
    write_int(nbt, "senseTarget", settings.target.ordinal());
    write_int(nbt, "senseAmount", settings.amount);
    write_int(nbt, "equality", settings.equality);
    write_bool(nbt, "strongSignal", settings.strong);
    write_bool(nbt, "allowlist", settings.allowlist);
    write_int(nbt, "radius", settings.radius);
    write_int(nbt, "sensed", settings.sensed);
}

/// One entity's type id, the string the entity checks read.
fn entity_kind_id(host: &dyn Host, entity: mod_api::EntityRef) -> Option<String> {
    entity.kind(host).map(|key| key.id(host))
}

/// Whether an entity's type is one `check` accepts; an unknown kind is not.
fn entity_kind_is(
    host: &dyn Host,
    entity: mod_api::EntityRef,
    check: impl FnOnce(&str) -> bool,
) -> bool {
    entity_kind_id(host, entity).is_some_and(|id| check(&id))
}

/// Whether an entity is what a target names: upstream
/// `SensorT1BE.isValidEntity`'s instanceof checks on the pin's own handles. The
/// jar forgot the check for LIVING (every entity matched); the enum and its
/// book say "All Living", so the port asks for a living one (an upstream
/// defect, fixed).
fn entity_matches(host: &dyn Host, entity: mod_api::EntityRef, target: SenseTarget) -> bool {
    match target {
        SenseTarget::Item => host.item_entity(entity).is_some(),
        SenseTarget::Living => host.living(entity).is_some(),
        SenseTarget::Player => entity_kind_id(host, entity).as_deref() == Some("minecraft:player"),
        SenseTarget::Hostile => entity_kind_is(host, entity, |id| host.entity_type_is_enemy(id)),
        SenseTarget::Passive => entity_kind_is(host, entity, |id| host.entity_type_is_animal(id)),
        SenseTarget::Adult | SenseTarget::Child => {
            let Some(id) = entity_kind_id(host, entity) else {
                return false;
            };
            if !host.entity_type_is_animal(&id) {
                return false;
            }
            let baby = match host.living(entity) {
                Some(living) => living.baby(host).unwrap_or(false),
                None => false,
            };
            (target == SenseTarget::Child) == baby
        }
        SenseTarget::Block | SenseTarget::Air => false,
    }
}

/// What one Sensor tick counts in its box: matching blocks for the block
/// targets, matching entities for the entity ones. `None` when the level cannot
/// answer the entity list.
fn sense_count(
    host: &mut dyn ServerHost,
    level: LevelRef,
    pos: [i32; 3],
    settings: &SensorSettings,
    filter: Option<&str>,
) -> Option<i32> {
    match settings.target {
        SenseTarget::Block | SenseTarget::Air => {
            let mut found = 0;
            for cell in runtime::sensor_cells(pos, settings.radius) {
                let Some(block) = level.block(&*host, cell) else {
                    continue;
                };
                let id = block.id(&*host);
                let air = id == "minecraft:air";
                // The jar returns isAir() for the air target, filter ignored.
                let matches = if settings.target == SenseTarget::Air {
                    air
                } else {
                    !air && runtime::filter_allows(settings.allowlist, filter, &id)
                };
                if matches {
                    found += 1;
                }
            }
            Some(found)
        }
        target => {
            let (min, max) = runtime::search_box(pos, settings.radius);
            let entities = level.entities_in(&*host, min, max)?;
            let mut found = 0;
            for entity in entities {
                if !entity_matches(&*host, entity, target) {
                    continue;
                }
                // The jar's entity filter matches an entity's spawn egg or
                // creature catcher; the pin has neither mapping, so only the
                // mode itself is left: a non-empty allowlist matches nothing.
                if !settings.allowlist {
                    found += 1;
                }
            }
            Some(found)
        }
    }
}

/// Whether a state is the Simple Sensor's (the part is scoped to the block, but
/// the hook contract asks a part to check the block first).
fn is_sensor_state(level: &dyn LevelHost, state: mod_api::BlockState) -> bool {
    level.state_block(state) == Some(SENSOR)
}

/// Re-read the Sensor's neighbours after its mirrored signal changed
/// (`Level.updateNeighborsAt`).
fn update_signal(host: &mut dyn ServerHost, level: LevelRef, pos: [i32; 3]) {
    let Some(state) = level.block_state(&*host, pos) else {
        return;
    };
    let _ = level.update_neighbors(host, pos, state, NeighbourUpdate::Neighbours);
}

#[mod_api::horizon_part]
impl BlockPart for SensorSignalPart {
    /// `BlockState.isSignalSource`: redstone wire beside the Sensor connects.
    fn is_signal_source(&self, level: &dyn LevelHost, event: &mut mod_api::IsSignalSourceEvent) {
        if is_sensor_state(level, event.state) {
            event.source = true;
        }
    }

    /// `BlockState.getSignal`/`getDirectSignal`: the signal the Sensor's tick
    /// mirrored. Upstream answers 15 on every face but the one it faces; with
    /// no facing property the port answers every face.
    fn block_signal(&self, level: &dyn LevelHost, event: &mut mod_api::BlockSignalEvent) {
        if !is_sensor_state(level, event.state) {
            return;
        }
        let pos = [event.pos.x, event.pos.y, event.pos.z];
        let signal = signal_at(event.dimension.key().id(), pos);
        event.signal = if event.direct {
            signal.direct
        } else {
            signal.weak
        };
    }
}

/// `BlockEntityPart`'s supertrait needs a `BlockPart` impl; the block-level
/// hooks are [`SensorSignalPart`]'s, so this one answers nothing.
#[mod_api::horizon_part]
impl BlockPart for SensorPart {}

#[mod_api::horizon_part]
impl BlockEntityPart for SensorPart {
    fn block_entity_ticks(&self, _: &dyn Host, event: &mut BlockEntityTicksEvent<'_>) {
        event.ticks = true;
    }

    fn block_entity_tick(&self, host: &mut dyn ServerHost, event: &mut BlockEntityTickEvent<'_>) {
        let Some(level) = in_place_level(host) else {
            return;
        };
        let pos = event.pos;
        let before = sensor_settings_of(&event.entity.nbt);
        let mut settings = before;
        let filter = match event.entity.items.get(SENSOR_SLOT) {
            Some(Some(stack)) => Some(stack.item().id(&*host)),
            _ => None,
        };
        let Some(found) = sense_count(&mut *host, level, pos, &settings, filter.as_deref()) else {
            return;
        };
        settings.sensed = found;
        let emit = runtime::count_meets(found, settings.amount, settings.equality);
        let signal = SensorSignal {
            weak: if emit { 15 } else { 0 },
            direct: if emit && settings.strong { 15 } else { 0 },
        };
        if set_signal(host.dimension(), pos, signal) {
            update_signal(host, level, pos);
        }
        if settings == before {
            *event.reply = BlockEntityTickReply::Unchanged;
        } else {
            store_sensor(&mut event.entity.nbt, &settings);
            *event.reply = BlockEntityTickReply::Changed;
        }
    }
}

/// The Sensor's one filter slot (upstream's `ANYSIZE_FILTER_SLOTS = 1`). It is
/// no item capability upstream (a hopper cannot touch `FilterBasicHandler`), so
/// no face reaches it; the container itself still answers the harness's
/// `item replace block ... container.0`.
fn sensor_slot() -> ModContainer {
    ModContainer {
        slots: SENSOR_SLOT + 1,
        faces: std::array::from_fn(|_| Vec::new()),
        inputs: Vec::new(),
        outputs: Vec::new(),
        menu: None,
    }
}

/// The Clicker (slice 27, gap 6): one machine slot holding the tool, a 20-tick
/// operation cycle and a fake player that clicks the block it faces. Upstream
/// `ClickerT1BE.doClick`: every `tickSpeed` ticks the fake player uses (or
/// breaks) the one block in front, or uses the item in the air. The content
/// block API gives a block no `facing` property, so the port saves a facing.
struct ClickerPart;

#[mod_api::horizon_part]
impl BlockPart for ClickerPart {}

#[mod_api::horizon_part]
impl BlockEntityPart for ClickerPart {
    fn block_entity_ticks(&self, _: &dyn mod_api::Host, event: &mut BlockEntityTicksEvent<'_>) {
        event.ticks = true;
    }

    fn block_entity_tick(&self, host: &mut dyn ServerHost, event: &mut BlockEntityTickEvent<'_>) {
        let Some(level) = in_place_level(host) else {
            return;
        };
        let pos = event.pos;
        let before = clicker_settings_of(&event.entity.nbt);
        let mut settings = before;
        let powered = level.has_neighbor_signal(&*host, pos);
        settings.redstone.sample(powered);
        let mut reported = false;
        if machine_ready(host.dimension(), pos) && settings.redstone.active() {
            let front = runtime::facing_cell(pos, settings.face);
            if let Some(block) = level.block(&*host, front) {
                let front_is_air = block.id(&*host) == "minecraft:air";
                if let Some(kind) =
                    runtime::click_kind(settings.mode, settings.target, front_is_air)
                {
                    let (ran, last) = click_with_fake_player(
                        &mut *host, level, event, pos, front, kind, &settings,
                    );
                    write_text(&mut event.entity.nbt, "last", &last);
                    reported = true;
                    if ran {
                        settings.clicked += 1;
                    }
                }
            }
        }
        if settings == before && !reported {
            *event.reply = BlockEntityTickReply::Unchanged;
        } else {
            store_clicker(&mut event.entity.nbt, &settings);
            *event.reply = BlockEntityTickReply::Changed;
        }
    }
}

/// One operation countdown per machine, keyed by level id and position.
type OperationCooldowns = Mutex<HashMap<(String, [i32; 3]), OperationCooldown>>;

/// The 20-tick operation countdown per machine block, keyed by level id and
/// position (upstream's `operationTicks` is not saved either).
fn operation_cooldowns() -> &'static OperationCooldowns {
    static COOLDOWNS: OnceLock<OperationCooldowns> = OnceLock::new();
    COOLDOWNS.get_or_init(|| Mutex::new(HashMap::new()))
}

/// One tick of the countdown at `pos`: true when an operation may run.
fn machine_ready(dimension: &str, pos: [i32; 3]) -> bool {
    operation_cooldowns()
        .lock()
        .expect("the operation countdown table is held for one short step")
        .entry((dimension.to_owned(), pos))
        .or_default()
        .step()
}

/// Start the countdown at `pos` over (a spent PULSE edge finishes a cycle).
fn restart_machine(dimension: &str, pos: [i32; 3]) {
    operation_cooldowns()
        .lock()
        .expect("the operation countdown table is held for one short step")
        .entry((dimension.to_owned(), pos))
        .or_default()
        .restart();
}

/// The Clicker's saved settings, read back and clamped.
fn clicker_settings_of(nbt: &Compound) -> ClickerSettings {
    let mut settings = ClickerSettings {
        mode: ClickMode::from_ordinal(read_int(nbt, "clickType")),
        target: ClickTarget::from_ordinal(read_int(nbt, "clickTarget")),
        sneaking: read_bool(nbt, "sneaking"),
        show_fake_player: read_bool(nbt, "showFakePlayer"),
        max_hold_ticks: read_int(nbt, "maxHoldTicks"),
        face: runtime::saved_face(match tag_of(nbt, "facing") {
            Some(Tag::Int(face)) => Some(*face),
            _ => None,
        }),
        clicked: read_int(nbt, "clicked"),
        redstone: RedstoneControl {
            mode: RedstoneMode::from_ordinal(read_int(nbt, "redstoneMode")),
            receiving: read_bool(nbt, "receivingRedstone"),
            pulsed: read_bool(nbt, "pulsed"),
        },
    };
    settings.normalise();
    settings
}

fn store_clicker(nbt: &mut Compound, settings: &ClickerSettings) {
    write_int(nbt, "clickType", settings.mode.ordinal());
    write_int(nbt, "clickTarget", settings.target.ordinal());
    write_bool(nbt, "sneaking", settings.sneaking);
    write_bool(nbt, "showFakePlayer", settings.show_fake_player);
    write_int(nbt, "maxHoldTicks", settings.max_hold_ticks);
    write_int(nbt, "facing", settings.face);
    write_int(nbt, "clicked", settings.clicked);
    write_int(nbt, "redstoneMode", settings.redstone.mode.ordinal());
    write_bool(nbt, "pulsed", settings.redstone.pulsed);
    write_bool(nbt, "receivingRedstone", settings.redstone.receiving);
}

/// Let the Clicker's fake player click `front` with the tool in its slot:
/// upstream `FakePlayerUtil`'s use (right click), air use or break. The scoped
/// action sets the held stack and the look, and gives back what the action
/// left. Answers whether the action ran and a one-word report for the status
/// line (`consumed`, `passed`, `blocked`, `refused <reason>`, `no-fake`).
fn click_with_fake_player(
    host: &mut dyn ServerHost,
    level: LevelRef,
    event: &mut BlockEntityTickEvent<'_>,
    origin: [i32; 3],
    front: [i32; 3],
    kind: runtime::ClickKind,
    settings: &ClickerSettings,
) -> (bool, String) {
    let held = event
        .entity
        .items
        .get(CLICKER_SLOT)
        .and_then(Option::as_ref)
        .cloned();
    let Some(fake) = host.fake_player(level, CLICKER_UUID, CLICKER_NAME) else {
        return (false, "no-fake".to_owned());
    };
    let aim = runtime::ClickAim::at(origin, settings.face);
    let setup = PlayerActionSetup::new(held, aim.eye, aim.yaw, aim.pitch, settings.sneaking);
    let action = match kind {
        runtime::ClickKind::UseBlock => PlayerAction::UseOn {
            hand: Hand::Main,
            pos: front,
            hit: BlockHit::new(aim.hit, aim.face, false),
        },
        runtime::ClickKind::UseAir => PlayerAction::UseItem { hand: Hand::Main },
        runtime::ClickKind::BreakBlock => PlayerAction::BreakBlock { pos: front },
    };
    let result = match fake.perform_action_scoped(host, action, setup) {
        Ok(result) => result,
        Err(refused) => return (false, format!("refused {refused:?}")),
    };
    if let Some(entry) = event.entity.items.get_mut(CLICKER_SLOT) {
        *entry = result.held;
    }
    let report = match result.outcome {
        mod_api::ActionOutcome::Consumed => "consumed",
        mod_api::ActionOutcome::Passed => "passed",
        mod_api::ActionOutcome::EffectBlocked(_) => "blocked",
        _ => "other",
    };
    (true, report.to_owned())
}

/// The Clicker's one machine slot, reachable from every face (upstream's
/// `MachineItemHandler`), with no menu this slice.
fn clicker_slot() -> ModContainer {
    ModContainer {
        slots: CLICKER_SLOT + 1,
        faces: std::array::from_fn(|_| vec![CLICKER_SLOT]),
        inputs: vec![CLICKER_SLOT],
        outputs: vec![CLICKER_SLOT],
        menu: None,
    }
}

/// The Dropper (slice 28, gap 6): once per 20-tick operation cycle it spawns
/// `dropCount` items from its one slot at the centre of the cell it faces,
/// with upstream's 0.3 motion and pick-up delay. The content block API gives a
/// block no `facing` property, so the face is saved.
struct DropperPart;

#[mod_api::horizon_part]
impl BlockPart for DropperPart {}

#[mod_api::horizon_part]
impl BlockEntityPart for DropperPart {
    fn block_entity_ticks(&self, _: &dyn mod_api::Host, event: &mut BlockEntityTicksEvent<'_>) {
        event.ticks = true;
    }

    fn block_entity_tick(&self, host: &mut dyn ServerHost, event: &mut BlockEntityTickEvent<'_>) {
        let Some(level) = in_place_level(host) else {
            return;
        };
        let pos = event.pos;
        let before = dropper_settings_of(&event.entity.nbt);
        let mut settings = before;
        let powered = level.has_neighbor_signal(&*host, pos);
        settings.redstone.sample(powered);
        let active = settings.redstone.active();
        // A spent PULSE edge finishes the cycle at once (upstream writes
        // `operationTicks = 0` when the drop list was empty).
        let pulse_edge = active && settings.redstone.mode == RedstoneMode::Pulse;
        let cycled = machine_ready(host.dimension(), pos);
        if pulse_edge && !cycled {
            restart_machine(host.dimension(), pos);
        }
        if active && (cycled || pulse_edge) {
            let dropped = drop_from_slot(host, level, event, pos, &settings);
            settings.dropped += dropped;
        }
        if settings == before {
            *event.reply = BlockEntityTickReply::Unchanged;
        } else {
            store_dropper(&mut event.entity.nbt, &settings);
            *event.reply = BlockEntityTickReply::Changed;
        }
    }
}

/// The Dropper's saved settings, read back and clamped.
fn dropper_settings_of(nbt: &Compound) -> DropperSettings {
    let mut settings = DropperSettings {
        drop_count: read_int(nbt, "dropCount"),
        pickup_delay: read_int(nbt, "pickupDelay"),
        face: runtime::saved_face(match tag_of(nbt, "facing") {
            Some(Tag::Int(face)) => Some(*face),
            _ => None,
        }),
        dropped: read_int(nbt, "dropped"),
        redstone: RedstoneControl {
            mode: RedstoneMode::from_ordinal(read_int(nbt, "redstoneMode")),
            receiving: read_bool(nbt, "receivingRedstone"),
            pulsed: read_bool(nbt, "pulsed"),
        },
    };
    // Upstream's `dropCount` starts at 1; an absent key reads 0, so a fresh
    // Dropper clamps back to the default rather than never dropping.
    settings.normalise();
    settings
}

fn store_dropper(nbt: &mut Compound, settings: &DropperSettings) {
    write_int(nbt, "dropCount", settings.drop_count);
    write_int(nbt, "pickupDelay", settings.pickup_delay);
    write_int(nbt, "facing", settings.face);
    write_int(nbt, "dropped", settings.dropped);
    write_int(nbt, "redstoneMode", settings.redstone.mode.ordinal());
    write_bool(nbt, "pulsed", settings.redstone.pulsed);
    write_bool(nbt, "receivingRedstone", settings.redstone.receiving);
}

/// Drop from the Dropper's slot: spawn `dropCount` (or what is left) at the
/// centre of the cell it faces, with upstream's motion and pick-up delay.
/// Answers how many items left the slot.
fn drop_from_slot(
    host: &mut dyn ServerHost,
    level: LevelRef,
    event: &mut BlockEntityTickEvent<'_>,
    pos: [i32; 3],
    settings: &DropperSettings,
) -> i32 {
    let Some(stack) = event
        .entity
        .items
        .get(DROPPER_SLOT)
        .and_then(Option::as_ref)
        .cloned()
    else {
        return 0;
    };
    let amount = drop_amount(stack.count(), settings.drop_count);
    if amount == 0 {
        return 0;
    }
    let split = stack.split(amount);
    let Some(taken) = split.taken else {
        return 0;
    };
    let point = drop_point(pos, settings.face);
    let motion = drop_motion(settings.face);
    let delay = u32::try_from(settings.pickup_delay).unwrap_or(0);
    if level
        .spawn_item_with_motion(host, point[0], point[1], point[2], taken, motion, delay)
        .is_err()
    {
        return 0;
    }
    if let Some(entry) = event.entity.items.get_mut(DROPPER_SLOT) {
        *entry = split.remainder;
    }
    i32::try_from(amount).unwrap_or(i32::MAX)
}

/// The Dropper's one machine slot, reachable from every face (upstream's
/// `MachineItemHandler`), with no menu this slice.
fn dropper_slot() -> ModContainer {
    ModContainer {
        slots: DROPPER_SLOT + 1,
        faces: std::array::from_fn(|_| vec![DROPPER_SLOT]),
        inputs: vec![DROPPER_SLOT],
        outputs: vec![DROPPER_SLOT],
        menu: None,
    }
}

/// The Blaze Ember bucket's item fluid handler: one bucket of
/// `justdirethings:refined_t2_fluid`, filled and drained whole, taking or
/// leaving the empty bucket - the pin's own `GameBucket` for water and lava,
/// for this mod's fluid.
struct FuelBucket {
    place: ItemPlace,
    fluid: mod_api::FluidKey,
    full: mod_api::ItemKey,
    empty: mod_api::ItemKey,
}

impl FuelBucket {
    /// Whether the place holds `item`.
    fn holds(&self, host: &mut dyn ServerHost, item: mod_api::ItemKey) -> bool {
        self.place
            .stack(host)
            .is_some_and(|stack| stack.item() == item)
    }

    /// One item here exchanged for `item`: a bucket when that goes through.
    fn exchange(&self, host: &mut dyn ServerHost, tx: &Transaction, item: mod_api::ItemKey) -> u32 {
        let item = ItemResource::of(&ItemStack::of(item));
        match self.place.exchange(host, tx, &item, 1) {
            1 => BUCKET_VOLUME as u32,
            _ => 0,
        }
    }
}

impl ResourceHandler<FluidResource> for FuelBucket {
    fn size(&self, _: &mut dyn ServerHost) -> usize {
        1
    }

    fn resource(&self, host: &mut dyn ServerHost, index: usize) -> Option<FluidResource> {
        if index == 0 && self.holds(host, self.full) {
            Some(FluidResource::of(&FluidStack::new(self.fluid, 1)))
        } else {
            None
        }
    }

    fn amount(&self, host: &mut dyn ServerHost, index: usize) -> u32 {
        self.resource(host, index)
            .map_or(0, |_| BUCKET_VOLUME as u32)
    }

    fn capacity(&self, host: &mut dyn ServerHost, index: usize, resource: &FluidResource) -> u32 {
        let same = resource.fluid().key() == Some(self.fluid);
        if index == 0 && same && self.holds(host, self.empty) {
            BUCKET_VOLUME as u32
        } else {
            0
        }
    }

    fn insert(
        &self,
        host: &mut dyn ServerHost,
        tx: &Transaction,
        index: usize,
        resource: &FluidResource,
        amount: u32,
    ) -> u32 {
        if amount < BUCKET_VOLUME as u32 || self.capacity(host, index, resource) == 0 {
            return 0;
        }
        self.exchange(host, tx, self.full)
    }

    fn extract(
        &self,
        host: &mut dyn ServerHost,
        tx: &Transaction,
        index: usize,
        resource: &FluidResource,
        amount: u32,
    ) -> u32 {
        if amount < BUCKET_VOLUME as u32 || self.resource(host, index).as_ref() != Some(resource) {
            return 0;
        }
        self.exchange(host, tx, self.empty)
    }
}

/// The registry name of `key`. The public host API reads names to keys only,
/// so this uses the SDK's `__private` name helper, as `extended_industrialization`
/// does for an item id.
fn fluid_name(key: mod_api::FluidKey) -> Option<String> {
    mod_api::__private::fluid_id(key).map(|id| id.to_owned())
}

/// Declare one refined fuel fluid in the world and give its bucket an item
/// fluid handler. `declare_world_fluid` registers the fluid's block, its
/// flowing form and the `<fluid>_bucket` item; the pin's built-in item provider
/// covers only `minecraft:{bucket,water_bucket,lava_bucket}`, so each mod bucket
/// gets this mod's one-tank, all-or-nothing handler (the shape of the pin's own
/// `GameBucket`).
fn declare_fuel_fluid(r: &mut dyn Registrar, fluid: &str, bucket: &'static str) {
    let _ = r.declare_world_fluid(fluid, WorldFluid::default());
    let key = format!("justdirethings:{fluid}");
    r.item_capability(&ITEM_FLUIDS, bucket, move |host, place| {
        let full = mod_api::Identifier::parse_namespaced(bucket)?;
        let empty = mod_api::Identifier::parse_namespaced(EMPTY_BUCKET)?;
        Some(Box::new(FuelBucket {
            place: place.clone(),
            fluid: host.fluid_key(&key)?,
            full: host.item_key(&full)?,
            empty: host.item_key(&empty)?,
        }) as Box<dyn ResourceHandler<FluidResource>>)
    });
}

/// Upstream `handleItemStack`: a fluid container in the fuel slot gives at most
/// one bucket to the tank, and its changed stack goes back to the slot. The
/// ticking block entity is out of the world, so its tank capability cannot be
/// reached: the container runs in a scratch place (`host.scratch_slots`) and
/// the tank is the runtime's. Returns the changed stack, the fluid's id and the
/// mB moved, or none with nothing changed.
fn drain_fuel_container(
    host: &mut dyn ServerHost,
    stack: &mod_api::ItemStack,
    tank: &Tank,
) -> Option<(mod_api::ItemStack, String, i32)> {
    if tank.room() <= 0 {
        return None;
    }
    host.transaction(|host, tx| {
        let place = host
            .scratch_slots(tx, stack.clone())
            .ok()
            .flatten()
            .ok_or(())?;
        let item = place.capability(host, &ITEM_FLUIDS).ok_or(())?;
        let mut moved = None;
        for index in 0..item.size(host) {
            let Some(resource) = item.resource(host, index) else {
                continue;
            };
            let held = item.amount(host, index);
            if held == 0 {
                continue;
            }
            let Some(id) = resource.fluid().key().and_then(fluid_name) else {
                continue;
            };
            let want = container_drain(tank, &id, held as i32);
            if want == 0 {
                continue;
            }
            let out = item.extract(host, tx, index, &resource, want as u32);
            if out > 0 {
                moved = Some((id, out as i32));
                break;
            }
        }
        let (id, moved) = moved.ok_or(())?;
        let (first, second) = host.scratch_take_slots(tx, &place).ok_or(())?;
        Ok::<_, ()>((first.or(second).ok_or(())?, id, moved))
    })
    .ok()
}

#[derive(Default)]
struct Mod;

#[mod_api::horizon_mod]
impl Hooks for Mod {
    fn register(&self, r: &mut dyn Registrar, _: &RegistrationContext) {
        let generator = r.block_key(GENERATOR);
        // `block_drops` runs with a read-only level host, so the item each
        // machine's data is written to is resolved here, and the placement
        // clamp listens on the same item.
        let generator_item = r.item_key(GENERATOR);
        let _ = GENERATOR_ITEM.set(generator_item);
        r.item_part(generator_item, MachineItemPart);
        let kind = r
            .block_entity_type(GENERATOR_TYPE)
            .blocks(&[GENERATOR])
            .build();
        let _ = r.block_entity_part(&kind, GeneratorPart);
        r.block_container(&generator, machine_slot(Some(GENERATOR_MENU)));
        r.menu_part(GENERATOR_MENU, GeneratorMenuPart);
        // The item carries the slot's stacks in `block_drops`, so the engine
        // must not scatter them on removal as a vanilla container's.
        r.block_container_keeps_contents(&generator);
        r.block_energy(&generator, buffer());
        // Slice 8: the fluid-burning sibling, with its own block entity kind,
        // its tank and its larger buffer.
        let fuel_generator = r.block_key(FUEL_GENERATOR);
        let fuel_generator_item = r.item_key(FUEL_GENERATOR);
        let _ = FUEL_GENERATOR_ITEM.set(fuel_generator_item);
        r.item_part(fuel_generator_item, MachineItemPart);
        let fuel_kind = r
            .block_entity_type(FUEL_GENERATOR_TYPE)
            .blocks(&[FUEL_GENERATOR])
            .build();
        let _ = r.block_entity_part(&fuel_kind, FuelGeneratorPart);
        r.block_part(fuel_generator, FuelGeneratorBlock);
        r.block_container(&fuel_generator, machine_slot(Some(FUEL_GENERATOR_MENU)));
        r.menu_part(FUEL_GENERATOR_MENU, FuelGeneratorMenuPart);
        r.block_container_keeps_contents(&fuel_generator);
        r.block_energy(&fuel_generator, fuel_buffer());
        r.block_fluids(&fuel_generator, fuel_tanks());
        // Slice 11 (gap 4): the Energy Transmitter - a buffer every face can
        // fill or drain, and a tick that moves FE between its neighbours.
        let transmitter = r.block_key(TRANSMITTER);
        let transmitter_item = r.item_key(TRANSMITTER);
        let _ = TRANSMITTER_ITEM.set(transmitter_item);
        r.item_part(transmitter_item, MachineItemPart);
        let transmitter_kind = r
            .block_entity_type(TRANSMITTER_TYPE)
            .blocks(&[TRANSMITTER])
            .build();
        let _ = r.block_entity_part(&transmitter_kind, EnergyTransmitterPart);
        r.block_container(&transmitter, transmitter_slot(Some(TRANSMITTER_MENU)));
        r.menu_part(TRANSMITTER_MENU, TransmitterMenuPart);
        r.block_container_keeps_contents(&transmitter);
        r.block_energy(&transmitter, transmitter_buffer());
        // Slice 25 (gap 6): the Item Collector - one slot the tick fills from
        // the dropped items around it, reachable from every face.
        let collector = r.block_key(COLLECTOR);
        let collector_item = r.item_key(COLLECTOR);
        let _ = COLLECTOR_ITEM.set(collector_item);
        r.item_part(collector_item, MachineItemPart);
        let collector_kind = r
            .block_entity_type(COLLECTOR_TYPE)
            .blocks(&[COLLECTOR])
            .build();
        let _ = r.block_entity_part(&collector_kind, CollectorPart);
        r.block_container(&collector, claim_slot());
        // Slice 26 (gap 6): the Simple Sensor - one filter slot, and the box
        // scan whose redstone answer its block part mirrors.
        let sensor = r.block_key(SENSOR);
        let sensor_item = r.item_key(SENSOR);
        let _ = SENSOR_ITEM.set(sensor_item);
        r.item_part(sensor_item, MachineItemPart);
        let sensor_kind = r.block_entity_type(SENSOR_TYPE).blocks(&[SENSOR]).build();
        let _ = r.block_entity_part(&sensor_kind, SensorPart);
        r.block_part(sensor, SensorSignalPart);
        r.block_container(&sensor, sensor_slot());
        // Slice 27 (gap 6): the Clicker - one tool slot and a fake player
        // clicking the block it faces.
        let clicker = r.block_key(CLICKER);
        let clicker_item = r.item_key(CLICKER);
        let _ = CLICKER_ITEM.set(clicker_item);
        r.item_part(clicker_item, MachineItemPart);
        let clicker_kind = r.block_entity_type(CLICKER_TYPE).blocks(&[CLICKER]).build();
        let _ = r.block_entity_part(&clicker_kind, ClickerPart);
        r.block_container(&clicker, clicker_slot());
        r.block_container_keeps_contents(&clicker);
        // Slice 28 (gap 6): the Dropper - one slot whose stack it spawns into
        // the cell it faces.
        let dropper = r.block_key(DROPPER);
        let dropper_item = r.item_key(DROPPER);
        let _ = DROPPER_ITEM.set(dropper_item);
        r.item_part(dropper_item, MachineItemPart);
        let dropper_kind = r.block_entity_type(DROPPER_TYPE).blocks(&[DROPPER]).build();
        let _ = r.block_entity_part(&dropper_kind, DropperPart);
        r.block_container(&dropper, dropper_slot());
        r.block_container_keeps_contents(&dropper);
        // Slice 19 (gap 4): the Pocket Generator is the battery the
        // transmitter's machine slot drains (`drainFromSlot`). Upstream's
        // `EnergyStorageItemStackNoReceive` takes no insert and gives up to its
        // capacity; its FE is the `forge_energy` int component.
        r.item_capability(&ITEM_ENERGY, POCKET_GENERATOR, |_host, place| {
            let component = ComponentId::new(POCKET_ENERGY)?;
            Some(Box::new(ItemComponentEnergy::new(
                place.clone(),
                component,
                POCKET_CAPACITY as u32,
                0,
                POCKET_CAPACITY as u32,
            )) as Box<dyn EnergyHandler>)
        });
        // Slice 21 (gap 5): one item container slot (upstream's
        // ComponentItemHandler size 1), its own burn while carried and its menu.
        let pocket_item = r.item_key(POCKET_GENERATOR);
        r.item_container(&pocket_item, |_host: &dyn Host| Some(1));
        r.item_part(pocket_item, PocketItemPart);
        // Slice 9 (gap 3b): Blaze Ember exists in the world - the pin brings its
        // block, its flowing form and its `<fluid>_bucket` item - and the
        // bucket's item fluid handler is this mod's (the pin's built-in one
        // covers only vanilla's three buckets). Slice 10 declares the other two
        // refined tiers, Voidflame and Eclipse Ember, the same way.
        for (fluid, bucket) in [
            ("refined_t2_fluid", REFINED_T2_BUCKET),
            ("refined_t3_fluid", REFINED_T3_BUCKET),
            ("refined_t4_fluid", REFINED_T4_BUCKET),
        ] {
            declare_fuel_fluid(r, fluid, bucket);
        }
    }

    /// `BlockDropsEvent` (gap 11): a broken machine's item carries its block
    /// entity's saved data as vanilla's `minecraft:block_entity_data`, which
    /// placement applies, so its buffer, burn, tank, faces and contents come
    /// back. Upstream `BaseMachineBlock.getDrops` saves the settings the same
    /// way (its own `CUSTOM_DATA_1`) and drops the slot's items separately.
    fn block_drops(&self, level: &dyn LevelHost, event: &mut BlockDropsEvent<'_>) -> Flow {
        let Some(block) = level.state_block(event.state) else {
            return Flow::Continue;
        };
        let Some(machine) = Machine::from_block(block) else {
            return Flow::Continue;
        };
        let (Some(item), Some(entity)) = (machine.item(), event.block_entity) else {
            return Flow::Continue;
        };
        let Some(saved) = level.block_entity_data(entity) else {
            return Flow::Continue;
        };
        if !carries(machine, &saved) {
            return Flow::Continue;
        }
        let patch = entity_patch(&saved, machine.type_id());
        for drop in event.drops.iter_mut() {
            if drop.stack.item() == item {
                let _ = drop.stack.apply_components(&patch);
            }
        }
        Flow::Continue
    }

    fn register_commands(&self, _host: &mut dyn ServerHost, event: &mut RegisterCommandsEvent<'_>) {
        event.commands.extend(declared_commands());
    }

    /// A right-click on one of this mod's machines opens its menu
    /// (`Player.open_menu`), the route a mod block's menu takes at this pin:
    /// the block's own class is no container, so nothing opens it by default.
    fn right_click_block(
        &self,
        host: mod_api::HostSide<'_>,
        event: &mut mod_api::RightClickBlockEvent<'_>,
    ) -> Flow {
        open_machine_menu(host, event)
    }

    fn run_mod_command(
        &self,
        host: &mut dyn ServerHost,
        event: &mut RunModCommandEvent<'_>,
    ) -> Flow {
        let invocation = event.command;
        let Some(CommandArgumentValue::BlockPos(pos)) = invocation.argument("pos") else {
            return Flow::Continue;
        };
        let pos = *pos;
        match invocation.literals.get(1).map(String::as_str) {
            Some("info") => {
                let line = match level_of(host, invocation) {
                    Some(level) => status_text(host, level, pos),
                    None => NO_BLOCK.to_owned(),
                };
                feedback(host, line);
                Flow::Cancel
            }
            Some("set") => {
                // The usage is registered at level 2; this second check keeps the harness control
                // closed even if a command source reaches it through a path that does not apply a
                // usage's level (a function with overrides, or a future dispatcher change).
                if !may_administer(source_permission(event.source)) {
                    feedback(
                        host,
                        "Only an operator may change a generator's buffer.".to_owned(),
                    );
                    return Flow::Cancel;
                }
                // A player's control reaches only a generator they could touch, whatever their
                // command level: the level gate above stops ordinary players, and this stops a
                // guest (or an operator) from rewriting a machine across the world. The console,
                // command blocks and functions are not player sources and keep acting anywhere.
                if is_player_source(event.source) && !within_reach(invocation.position, pos) {
                    feedback(host, "That generator is out of reach.".to_owned());
                    return Flow::Cancel;
                }
                let Some(CommandArgumentValue::Integer(amount)) = invocation.argument("amount")
                else {
                    feedback(host, "The amount must be a whole number of FE.".to_owned());
                    return Flow::Cancel;
                };
                match set_energy(host, invocation, pos, *amount) {
                    Some(after) => feedback(host, format!("Energy set to {after} FE.")),
                    None => feedback(host, NO_BLOCK.to_owned()),
                }
                Flow::Cancel
            }
            Some("mode") => {
                // Upstream changes this from the machine's GUI button; this slice has no menu
                // (gap 2), so the harness control stands in — with the same operator gate and
                // reach as `set`, because it changes another block's saved state.
                if !may_administer(source_permission(event.source)) {
                    feedback(
                        host,
                        "Only an operator may change a generator's redstone mode.".to_owned(),
                    );
                    return Flow::Cancel;
                }
                if is_player_source(event.source) && !within_reach(invocation.position, pos) {
                    feedback(host, "That generator is out of reach.".to_owned());
                    return Flow::Cancel;
                }
                let Some(CommandArgumentValue::String(wanted)) = invocation.argument("mode") else {
                    feedback(host, "The mode must be a word.".to_owned());
                    return Flow::Cancel;
                };
                let Some(mode) = RedstoneMode::parse(&wanted.clone()) else {
                    feedback(
                        host,
                        format!("Unknown redstone mode {wanted}: use ignored, low, high or pulse."),
                    );
                    return Flow::Cancel;
                };
                match set_mode(host, invocation, pos, mode) {
                    Some(()) => feedback(host, format!("Redstone mode set to {}.", mode.name())),
                    None => feedback(host, NO_BLOCK.to_owned()),
                }
                Flow::Cancel
            }
            Some("fluid") => {
                // A harness control like `set`: upstream fills the tank through its GUI
                // or a bucket, and the tank has no player-facing command.
                if !may_administer(source_permission(event.source)) {
                    feedback(
                        host,
                        "Only an operator may change a generator's tank.".to_owned(),
                    );
                    return Flow::Cancel;
                }
                if is_player_source(event.source) && !within_reach(invocation.position, pos) {
                    feedback(host, "That generator is out of reach.".to_owned());
                    return Flow::Cancel;
                }
                let (
                    Some(CommandArgumentValue::String(name)),
                    Some(CommandArgumentValue::Integer(amount)),
                ) = (invocation.argument("fluid"), invocation.argument("amount"))
                else {
                    feedback(host, "A fluid name and an amount are required.".to_owned());
                    return Flow::Cancel;
                };
                let id = fluid_id(name);
                let amount = (*amount).clamp(0, TANK_CAPACITY);
                match set_tank(host, invocation, pos, &id, amount) {
                    Some(()) => feedback(host, format!("Tank set to {id} {amount} mB.")),
                    None => feedback(host, "That generator has no tank.".to_owned()),
                }
                Flow::Cancel
            }
            Some("side") => {
                // A harness control like `mode`: upstream edits the
                // transmitter's settings in its GUI, which this port has no
                // menu for, so the saved faces are written by command.
                if !may_administer(source_permission(event.source)) {
                    feedback(
                        host,
                        "Only an operator may change a transmitter's faces.".to_owned(),
                    );
                    return Flow::Cancel;
                }
                if is_player_source(event.source) && !within_reach(invocation.position, pos) {
                    feedback(host, "That transmitter is out of reach.".to_owned());
                    return Flow::Cancel;
                }
                let (
                    Some(CommandArgumentValue::String(face)),
                    Some(CommandArgumentValue::String(wanted)),
                ) = (invocation.argument("side"), invocation.argument("mode"))
                else {
                    feedback(host, "A side and a mode are required.".to_owned());
                    return Flow::Cancel;
                };
                let Some(mode) = SideMode::parse(&wanted.clone()) else {
                    feedback(
                        host,
                        format!("Unknown side mode {wanted}: use both, pull, push or off."),
                    );
                    return Flow::Cancel;
                };
                match set_side(host, invocation, pos, &face.clone(), mode) {
                    Some(()) => feedback(host, format!("Side {face} set to {}.", mode.name())),
                    None => feedback(host, NO_BLOCK.to_owned()),
                }
                Flow::Cancel
            }
            Some("area") => {
                // A harness control like `side`: upstream edits the area scan
                // in its GUI, and this port's menu only shows its settings.
                if !may_administer(source_permission(event.source)) {
                    feedback(
                        host,
                        "Only an operator may change a transmitter's area.".to_owned(),
                    );
                    return Flow::Cancel;
                }
                if is_player_source(event.source) && !within_reach(invocation.position, pos) {
                    feedback(host, "That transmitter is out of reach.".to_owned());
                    return Flow::Cancel;
                }
                let Some(CommandArgumentValue::Integer(radius)) = invocation.argument("radius")
                else {
                    feedback(host, "An area radius is required.".to_owned());
                    return Flow::Cancel;
                };
                match set_area(host, invocation, pos, *radius) {
                    Some(after) => feedback(host, format!("Area radius set to {after}.")),
                    None => feedback(host, NO_BLOCK.to_owned()),
                }
                Flow::Cancel
            }
            Some("filter") => {
                // A harness control like `side`/`area`: upstream edits the
                // filter's flags in its GUI, and the port has no GUI button.
                if !may_administer(source_permission(event.source)) {
                    feedback(
                        host,
                        "Only an operator may change a transmitter's filter.".to_owned(),
                    );
                    return Flow::Cancel;
                }
                if is_player_source(event.source) && !within_reach(invocation.position, pos) {
                    feedback(host, "That transmitter is out of reach.".to_owned());
                    return Flow::Cancel;
                }
                let (
                    Some(CommandArgumentValue::String(allowlist)),
                    Some(CommandArgumentValue::String(comparenbt)),
                ) = (
                    invocation.argument("allowlist"),
                    invocation.argument("comparenbt"),
                )
                else {
                    feedback(host, "Two flags are required.".to_owned());
                    return Flow::Cancel;
                };
                let (Some(allowlist), Some(comparenbt)) = (
                    parse_bool(&allowlist.clone()),
                    parse_bool(&comparenbt.clone()),
                ) else {
                    feedback(host, "The filter flags are true or false.".to_owned());
                    return Flow::Cancel;
                };
                match set_filter(host, invocation, pos, allowlist, comparenbt) {
                    Some(()) => {
                        let list = if allowlist { "allow" } else { "deny" };
                        let components = if comparenbt { "nbt" } else { "item" };
                        feedback(
                            host,
                            format!("Filter set to {list} (comparing {components})."),
                        );
                    }
                    None => feedback(host, NO_BLOCK.to_owned()),
                }
                Flow::Cancel
            }
            Some("energy") => {
                // A harness control like `set`: upstream charges the slot's
                // battery from the pocket generator's own menu, which this
                // port does not carry (gap 5).
                if !may_administer(source_permission(event.source)) {
                    feedback(
                        host,
                        "Only an operator may change a battery's charge.".to_owned(),
                    );
                    return Flow::Cancel;
                }
                if is_player_source(event.source) && !within_reach(invocation.position, pos) {
                    feedback(host, "That machine is out of reach.".to_owned());
                    return Flow::Cancel;
                }
                let Some(CommandArgumentValue::Integer(amount)) = invocation.argument("amount")
                else {
                    feedback(host, "The amount must be a whole number of FE.".to_owned());
                    return Flow::Cancel;
                };
                match set_item_energy(host, invocation, pos, *amount) {
                    Some(after) => feedback(host, format!("Battery set to {after} FE.")),
                    None => feedback(host, "No battery item in that machine's slot.".to_owned()),
                }
                Flow::Cancel
            }
            Some("sensor") => {
                // A harness control like `mode`: upstream edits these in the
                // sensor's GUI, which this port has no menu for.
                if !may_administer(source_permission(event.source)) {
                    feedback(
                        host,
                        "Only an operator may change a sensor's settings.".to_owned(),
                    );
                    return Flow::Cancel;
                }
                if is_player_source(event.source) && !within_reach(invocation.position, pos) {
                    feedback(host, "That sensor is out of reach.".to_owned());
                    return Flow::Cancel;
                }
                let arguments = (
                    invocation.argument("target"),
                    invocation.argument("amount"),
                    invocation.argument("equality"),
                    invocation.argument("strong"),
                );
                let (
                    Some(CommandArgumentValue::String(target)),
                    Some(CommandArgumentValue::Integer(amount)),
                    Some(CommandArgumentValue::String(equality)),
                    Some(CommandArgumentValue::String(strong)),
                ) = arguments
                else {
                    feedback(
                        host,
                        "A target, an amount, an equality and a strong flag are required."
                            .to_owned(),
                    );
                    return Flow::Cancel;
                };
                let Some(sense) = SenseTarget::parse(&target.clone()) else {
                    feedback(host, format!("Unknown sense target {target}."));
                    return Flow::Cancel;
                };
                let Some(order) = runtime::equality_ordinal(&equality.clone()) else {
                    feedback(
                        host,
                        format!("Unknown equality {equality}: use gt, lt or eq."),
                    );
                    return Flow::Cancel;
                };
                let Some(strong) = parse_bool(&strong.clone()) else {
                    feedback(host, "The strong flag is true or false.".to_owned());
                    return Flow::Cancel;
                };
                match set_sensor(host, invocation, pos, sense, *amount, order, strong) {
                    Some(()) => {
                        let line = format!(
                            "Sensor set to target {}, amount {}, equality {}, strong {strong}.",
                            sense.name(),
                            (*amount).max(0),
                            runtime::equality_name(order),
                        );
                        feedback(host, line);
                    }
                    None => feedback(host, NO_BLOCK.to_owned()),
                }
                Flow::Cancel
            }
            Some("clicker") => {
                // A harness control like `sensor`: upstream edits these in the
                // clicker's GUI, which this port has no menu for.
                if !may_administer(source_permission(event.source)) {
                    feedback(
                        host,
                        "Only an operator may change a clicker's settings.".to_owned(),
                    );
                    return Flow::Cancel;
                }
                if is_player_source(event.source) && !within_reach(invocation.position, pos) {
                    feedback(host, "That clicker is out of reach.".to_owned());
                    return Flow::Cancel;
                }
                let arguments = (
                    invocation.argument("mode"),
                    invocation.argument("target"),
                    invocation.argument("sneak"),
                    invocation.argument("face"),
                );
                let (
                    Some(CommandArgumentValue::String(mode)),
                    Some(CommandArgumentValue::String(target)),
                    Some(CommandArgumentValue::String(sneak)),
                    Some(CommandArgumentValue::String(face)),
                ) = arguments
                else {
                    feedback(
                        host,
                        "A mode, a target, a sneak flag and a face are required.".to_owned(),
                    );
                    return Flow::Cancel;
                };
                let Some(mode) = ClickMode::parse(&mode.clone()) else {
                    feedback(host, format!("Unknown click mode {mode}."));
                    return Flow::Cancel;
                };
                let Some(target) = ClickTarget::parse(&target.clone()) else {
                    feedback(host, format!("Unknown click target {target}."));
                    return Flow::Cancel;
                };
                let Some(sneak) = parse_bool(&sneak.clone()) else {
                    feedback(host, "The sneak flag is true or false.".to_owned());
                    return Flow::Cancel;
                };
                let Some(face) = side_index(&face.clone()) else {
                    feedback(
                        host,
                        "Unknown face: use down, up, north, south, west or east.".to_owned(),
                    );
                    return Flow::Cancel;
                };
                match set_clicker(host, invocation, pos, mode, target, sneak, face as i32) {
                    Some(()) => {
                        let line = format!(
                            "Clicker set to mode {}, target {}, sneak {sneak}, face {}.",
                            mode.name(),
                            target.name(),
                            runtime::face_name(face as i32),
                        );
                        feedback(host, line);
                    }
                    None => feedback(host, NO_BLOCK.to_owned()),
                }
                Flow::Cancel
            }
            Some("dropper") => {
                // A harness control like `clicker`: upstream edits these in
                // the dropper's GUI, which this port has no menu for.
                if !may_administer(source_permission(event.source)) {
                    feedback(
                        host,
                        "Only an operator may change a dropper's settings.".to_owned(),
                    );
                    return Flow::Cancel;
                }
                if is_player_source(event.source) && !within_reach(invocation.position, pos) {
                    feedback(host, "That dropper is out of reach.".to_owned());
                    return Flow::Cancel;
                }
                let arguments = (
                    invocation.argument("count"),
                    invocation.argument("delay"),
                    invocation.argument("face"),
                );
                let (
                    Some(CommandArgumentValue::Integer(count)),
                    Some(CommandArgumentValue::Integer(delay)),
                    Some(CommandArgumentValue::String(face)),
                ) = arguments
                else {
                    feedback(host, "A count, a delay and a face are required.".to_owned());
                    return Flow::Cancel;
                };
                let Some(face) = side_index(&face.clone()) else {
                    feedback(
                        host,
                        "Unknown face: use down, up, north, south, west or east.".to_owned(),
                    );
                    return Flow::Cancel;
                };
                match set_dropper(host, invocation, pos, *count, *delay, face as i32) {
                    Some((count, delay)) => {
                        let line = format!(
                            "Dropper set to drop {count}, delay {delay}, face {}.",
                            runtime::face_name(face as i32),
                        );
                        feedback(host, line);
                    }
                    None => feedback(host, NO_BLOCK.to_owned()),
                }
                Flow::Cancel
            }
            _ => Flow::Continue,
        }
    }

    /// A click in one of this mod's pocket menus: the pin moves nothing for a
    /// menu a mod opened, so the port moves the click itself (pickup/place
    /// between the menu slot and the cursor) and then syncs the fuel slot into
    /// the held pocket generator. Other click modes move nothing (recorded).
    fn menu_clicked(&self, host: &mut dyn ServerHost, event: &mut MenuClickedEvent) {
        let key = (event.uuid, event.window);
        let mine = pocket_menus()
            .lock()
            .expect("the pocket menu table is held for one short step")
            .contains(&key);
        if !mine {
            return;
        }
        let Some(menu) = host.menu(event.uuid, event.window) else {
            pocket_menus()
                .lock()
                .expect("the pocket menu table is held for one short step")
                .remove(&key);
            return;
        };
        let Ok(index) = usize::try_from(event.slot) else {
            return;
        };
        if event.mode == 0 {
            pickup_menu_click(host, menu, index, event.button == 1);
        }
        sync_pocket_fuel(host, event.uuid, event.window);
    }

    /// The pocket menu closed: sync its fuel slot once more, then forget it.
    fn menu_closed(&self, host: &mut dyn ServerHost, event: &mut MenuClosedEvent) {
        let key = (event.uuid, event.window);
        let mine = pocket_menus()
            .lock()
            .expect("the pocket menu table is held for one short step")
            .remove(&key);
        if mine {
            sync_pocket_fuel(host, event.uuid, event.window);
        }
    }
}

/// The usages this mod declares. `set` is a harness control that writes another block's saved
/// energy, so it is an operator command (level 2), not something any player may run at any loaded
/// generator's coordinates; `info` is a read-only status line any player may ask for. `mode`
/// stands in for upstream's GUI button (this slice has no menu) and is operator-only for the
/// same reason `set` is.
fn declared_commands() -> Vec<Command> {
    vec![
        Command::new("justdirethings info <pos:block_pos>"),
        Command::op("justdirethings set <amount:integer> <pos:block_pos>", 2),
        Command::op("justdirethings mode <mode:word> <pos:block_pos>", 2),
        Command::op(
            "justdirethings fluid <fluid:word> <amount:integer> <pos:block_pos>",
            2,
        ),
        Command::op(
            "justdirethings side <side:word> <mode:word> <pos:block_pos>",
            2,
        ),
        Command::op("justdirethings area <radius:integer> <pos:block_pos>", 2),
        Command::op(
            "justdirethings filter <allowlist:word> <comparenbt:word> <pos:block_pos>",
            2,
        ),
        Command::op("justdirethings energy <amount:integer> <pos:block_pos>", 2),
        Command::op(
            "justdirethings sensor <target:word> <amount:integer> <equality:word> \
             <strong:word> <pos:block_pos>",
            2,
        ),
        Command::op(
            "justdirethings clicker <mode:word> <target:word> <sneak:word> \
             <face:word> <pos:block_pos>",
            2,
        ),
        Command::op(
            "justdirethings dropper <count:integer> <delay:integer> <face:word> \
             <pos:block_pos>",
            2,
        ),
    ]
}

/// The fluid id a harness `<fluid:word>` names. A word cannot carry `:`, so the
/// vanilla fluids this harness uses are spelled bare and everything else is
/// read as this mod's own fluid (`refined_t2_fluid` -> `justdirethings:refined_t2_fluid`).
fn fluid_id(word: &str) -> String {
    match word {
        "water" | "lava" | "milk" => format!("minecraft:{word}"),
        other => format!("justdirethings:{other}"),
    }
}

/// Whether the source is a player (whose hand has a reach), rather than the console, a command
/// block or a function.
fn is_player_source(source: &mod_api::CommandSource) -> bool {
    matches!(source, mod_api::CommandSource::Player { .. })
}

/// A player's interaction reach, in blocks: vanilla's ~4.5 plus a margin.
const REACH: f64 = 6.0;

/// Whether `pos` is within a source at `at`, measured to the block's centre.
fn within_reach(at: [f64; 3], pos: [i32; 3]) -> bool {
    let dx = at[0] - (f64::from(pos[0]) + 0.5);
    let dy = at[1] - (f64::from(pos[1]) + 0.5);
    let dz = at[2] - (f64::from(pos[2]) + 0.5);
    dx * dx + dy * dy + dz * dz <= REACH * REACH
}

/// The permission a command source runs at, or `None` for a source that is not a player (the
/// console, a command block, a function): those are already privileged by the game.
fn source_permission(source: &mod_api::CommandSource) -> Option<mod_api::PermissionLevel> {
    match source {
        mod_api::CommandSource::Player { permission, .. } => Some(*permission),
        _ => None,
    }
}

/// Whether a source at `permission` may run an administrative write. A non-player source is the
/// console, a command block or a function, all of which the game runs at level 2 or above.
fn may_administer(permission: Option<mod_api::PermissionLevel>) -> bool {
    permission.is_none_or(|level| level >= mod_api::PermissionLevel::Gamemasters)
}

/// A machine's one item slot: reachable from every face, as upstream's
/// `GeneratorItemHandler` (and the transmitter's `MachineItemHandler`).
/// `menu` is the menu type right-clicking the block opens, when the block has
/// one.
fn machine_slot(menu: Option<&str>) -> ModContainer {
    ModContainer {
        slots: FUEL_SLOT + 1,
        faces: std::array::from_fn(|_| vec![FUEL_SLOT]),
        inputs: vec![FUEL_SLOT],
        outputs: vec![FUEL_SLOT],
        menu: menu.map(str::to_owned),
    }
}

/// The transmitter's container: upstream's one machine slot plus the nine
/// filter slots. Only the machine slot is reachable from the faces - upstream's
/// machine handler and filter handler are separate capabilities, and a hopper
/// cannot touch `FilterBasicHandler` here either.
fn transmitter_slot(menu: Option<&str>) -> ModContainer {
    ModContainer {
        slots: FUEL_SLOT + 1 + FILTER_SLOTS,
        faces: std::array::from_fn(|_| vec![FUEL_SLOT]),
        inputs: vec![FUEL_SLOT],
        outputs: vec![FUEL_SLOT],
        menu: menu.map(str::to_owned),
    }
}

/// The Item Collector's one-slot claim buffer, reachable from every face so a
/// hopper can take what it collects (upstream's `IItemHandler` target is the
/// inventory the block faces; this slice keeps the claim in the block itself).
fn claim_slot() -> ModContainer {
    ModContainer {
        slots: COLLECTOR_SLOT + 1,
        faces: std::array::from_fn(|_| vec![COLLECTOR_SLOT]),
        inputs: vec![COLLECTOR_SLOT],
        outputs: vec![COLLECTOR_SLOT],
        menu: None,
    }
}

/// The insert-only buffer. Upstream's storage is an `EnergyStorageNoReceive` of
/// `GENERATOR_T1_MAX_FE`, so nothing may fill it.
fn buffer() -> ModEnergyBuffer {
    ModEnergyBuffer {
        capacity: CAPACITY,
        max_insert: 0,
        max_extract: CAPACITY,
        insert_faces: [false; 6],
        extract_faces: [true; 6],
    }
}

/// The Fuel Generator's buffer: the same no-receive storage at
/// `GENERATOR_FLUID_T1_MAX_FE`.
fn fuel_buffer() -> ModEnergyBuffer {
    ModEnergyBuffer {
        capacity: FUEL_CAPACITY,
        max_insert: 0,
        max_extract: FUEL_CAPACITY,
        insert_faces: [false; 6],
        extract_faces: [true; 6],
    }
}

/// The Fuel Generator's one 4,000 mB tank, reached from every face, fillable and
/// drainable there (upstream's `JustDireFluidTank` has no side restriction).
fn fuel_tanks() -> ModFluidTanks {
    let mut tanks = ModFluidTanks::default();
    tanks.tanks = vec![TANK_CAPACITY];
    tanks.faces = std::array::from_fn(|_| vec![0]);
    tanks.inputs = vec![0];
    tanks.outputs = vec![0];
    tanks
}

/// The Energy Transmitter's buffer: `ENERGY_TRANSMITTER_T1_MAX_RF` of 1,000,000
/// FE, 1,000 FE per insert and extract call, both ways on every face. Upstream
/// answers the energy capability on the block's `facing` side only
/// (`JustDireThings.java:295`); the content block API at this pin has no
/// `facing` property, which is recorded in `notes.md`.
fn transmitter_buffer() -> ModEnergyBuffer {
    ModEnergyBuffer {
        capacity: TRANSMITTER_CAPACITY,
        max_insert: TRANSMITTER_FE_PER_TICK,
        max_extract: TRANSMITTER_FE_PER_TICK,
        insert_faces: [true; 6],
        extract_faces: [true; 6],
    }
}

/// A compound is keyed by Java's lossless UTF-16 strings (`JavaString`), which
/// this API does not export by name, so a lookup spells the key the way Java
/// does and compares the stored units.
fn read_int(nbt: &Compound, key: &str) -> i32 {
    let units: Vec<u16> = key.encode_utf16().collect();
    match nbt.iter().find(|(name, _)| name.0 == units) {
        Some((_, Tag::Int(value))) => *value,
        _ => 0,
    }
}

fn write_int(nbt: &mut Compound, key: &str, value: i32) {
    nbt.insert(key.into(), Tag::Int(value));
}

/// NBT has no boolean: upstream's `tag.putBoolean` writes a byte, and so do we.
fn read_bool(nbt: &Compound, key: &str) -> bool {
    let units: Vec<u16> = key.encode_utf16().collect();
    match nbt.iter().find(|(name, _)| name.0 == units) {
        Some((_, Tag::Byte(value))) => *value != 0,
        _ => false,
    }
}

fn write_bool(nbt: &mut Compound, key: &str, value: bool) {
    nbt.insert(key.into(), Tag::Byte(i8::from(value)));
}

/// A short text value (NBT's string tag), for the Clicker's last-action report.
fn write_text(nbt: &mut Compound, key: &str, value: &str) {
    nbt.insert(key.into(), Tag::String(value.into()));
}

fn read_text(nbt: &Compound, key: &str, fallback: &str) -> String {
    match tag_of(nbt, key) {
        Some(Tag::String(value)) => value.to_string_lossy(),
        _ => fallback.to_owned(),
    }
}

/// The state as upstream saves it: `energy`, `feRemaining`, `burnRemaining`,
/// `maxBurn`, `fuelBurnMultiplier`, `redstoneMode`, `pulsed`, `receivingRedstone`.
fn state_of(nbt: &Compound) -> Generator {
    let mut state = Generator {
        energy: clamp_energy(read_int(nbt, "energy"), CAPACITY),
        fe_remaining: read_int(nbt, "feRemaining"),
        burn_remaining: read_int(nbt, "burnRemaining"),
        max_burn: read_int(nbt, "maxBurn"),
        fuel_multiplier: read_int(nbt, "fuelBurnMultiplier"),
        redstone: RedstoneControl {
            mode: RedstoneMode::from_ordinal(read_int(nbt, "redstoneMode")),
            receiving: read_bool(nbt, "receivingRedstone"),
            pulsed: read_bool(nbt, "pulsed"),
        },
    };
    // An old save without `fuelBurnMultiplier` reads 0; 1 is the default.
    if state.fuel_multiplier == 0 {
        state.fuel_multiplier = 1;
    }
    state.normalise();
    state
}

fn store(nbt: &mut Compound, state: &Generator) {
    write_int(nbt, "energy", state.energy);
    write_int(nbt, "feRemaining", state.fe_remaining);
    write_int(nbt, "burnRemaining", state.burn_remaining);
    write_int(nbt, "maxBurn", state.max_burn);
    write_int(nbt, "fuelBurnMultiplier", state.fuel_multiplier);
    write_int(nbt, "redstoneMode", state.redstone.mode.ordinal());
    write_bool(nbt, "pulsed", state.redstone.pulsed);
    write_bool(nbt, "receivingRedstone", state.redstone.receiving);
}

/// One key of a compound, matched by Java's UTF-16 spelling.
fn tag_of<'a>(map: &'a Compound, key: &str) -> Option<&'a Tag> {
    let units: Vec<u16> = key.encode_utf16().collect();
    map.iter()
        .find(|(name, _)| name.0 == units)
        .map(|(_, tag)| tag)
}

/// The tank as the game saves a mod block's fluids (`native_fluids.rs`): a list
/// of `{Fluid: <id>, Amount: <mB>}` compounds under `fluids`, the first ours.
fn read_tank(nbt: &Compound) -> Tank {
    let Some(Tag::List(list)) = tag_of(nbt, FLUIDS) else {
        return Tank::default();
    };
    for tag in list {
        let Tag::Compound(map) = tag else { continue };
        let fluid = match tag_of(map, "Fluid") {
            Some(Tag::String(id)) if id.to_string_lossy() != "minecraft:empty" => {
                id.to_string_lossy()
            }
            _ => continue,
        };
        let amount = match tag_of(map, "Amount") {
            Some(Tag::Int(amount)) => *amount,
            _ => 0,
        };
        let mut tank = Tank {
            fluid: Some(fluid),
            amount,
        };
        tank.normalise();
        return tank;
    }
    Tank::default()
}

fn write_tank(nbt: &mut Compound, tank: &Tank) {
    let list = match (&tank.fluid, tank.amount) {
        (Some(fluid), amount) if amount > 0 => {
            let mut map = Compound::new();
            map.insert("Fluid".into(), Tag::String(fluid.as_str().into()));
            map.insert("Amount".into(), Tag::Int(amount));
            vec![Tag::Compound(map)]
        }
        _ => Vec::new(),
    };
    nbt.insert(FLUIDS.into(), Tag::List(list));
}

fn fuel_state_of(nbt: &Compound) -> FuelGenerator {
    let mut state = FuelGenerator {
        energy: clamp_energy(read_int(nbt, "energy"), FUEL_CAPACITY),
        tank: read_tank(nbt),
        redstone: RedstoneControl {
            mode: RedstoneMode::from_ordinal(read_int(nbt, "redstoneMode")),
            receiving: read_bool(nbt, "receivingRedstone"),
            pulsed: read_bool(nbt, "pulsed"),
        },
    };
    state.normalise();
    state
}

fn store_fuel(nbt: &mut Compound, state: &FuelGenerator) {
    write_int(nbt, "energy", state.energy);
    write_tank(nbt, &state.tank);
    write_int(nbt, "redstoneMode", state.redstone.mode.ordinal());
    write_bool(nbt, "pulsed", state.redstone.pulsed);
    write_bool(nbt, "receivingRedstone", state.redstone.receiving);
}

/// The key one face's mode is saved under (`side0..side5`, in `Direction::ALL`'s
/// order).
fn side_key(index: usize) -> String {
    format!("side{index}")
}

/// The transmitter as upstream saves it: `energy`, the redstone control's
/// three keys, the six faces, the area radius and the filter's two flags
/// (`FilterableBE.saveFilterSettings` writes `allowlist` and `compareNBT`; its
/// `blockitemfilter` has no consumer in this port).
fn transmitter_state_of(nbt: &Compound) -> Transmitter {
    let mut state = Transmitter {
        energy: clamp_energy(read_int(nbt, "energy"), TRANSMITTER_CAPACITY),
        redstone: RedstoneControl {
            mode: RedstoneMode::from_ordinal(read_int(nbt, "redstoneMode")),
            receiving: read_bool(nbt, "receivingRedstone"),
            pulsed: read_bool(nbt, "pulsed"),
        },
        sides: std::array::from_fn(|index| SideMode::from_ordinal(read_int(nbt, &side_key(index)))),
        radius: read_int(nbt, "area"),
        filter: FilterSettings {
            allowlist: read_bool(nbt, "allowlist"),
            compare_nbt: read_bool(nbt, "compareNBT"),
        },
    };
    state.normalise();
    state
}

fn store_transmitter(nbt: &mut Compound, state: &Transmitter) {
    write_int(nbt, "energy", state.energy);
    write_int(nbt, "redstoneMode", state.redstone.mode.ordinal());
    write_bool(nbt, "pulsed", state.redstone.pulsed);
    write_bool(nbt, "receivingRedstone", state.redstone.receiving);
    write_int(nbt, "area", state.radius);
    write_bool(nbt, "allowlist", state.filter.allowlist);
    write_bool(nbt, "compareNBT", state.filter.compare_nbt);
    for (index, mode) in state.sides.iter().enumerate() {
        write_int(nbt, &side_key(index), mode.ordinal());
    }
}

/// The block position one step from `pos` through `face`.
fn offset(pos: [i32; 3], face: Direction) -> [i32; 3] {
    let [dx, dy, dz] = face.normal();
    [pos[0] + dx, pos[1] + dy, pos[2] + dz]
}

/// An energy amount (the host speaks `u32`) as the buffer's `i32`.
fn energy_i32(amount: u32) -> i32 {
    i32::try_from(amount).unwrap_or(i32::MAX)
}

/// One tick of transfer: read each face's neighbour, plan the moves (the pure
/// [`Transmitter::plan`]) and run them in one transaction, so a failed move
/// leaves the world as it was. Returns how much FE moved.
fn move_through_faces(
    host: &mut dyn ServerHost,
    level: LevelRef,
    pos: [i32; 3],
    state: &mut Transmitter,
) -> i32 {
    let mut neighbours = [None; 6];
    for (index, face) in Direction::ALL.into_iter().enumerate() {
        if state.sides[index] == SideMode::Off {
            continue;
        }
        let at = offset(pos, face);
        if let Some(capability) = level.capability(&mut *host, &ENERGY, at, Some(face.opposite())) {
            neighbours[index] = Some(Neighbour {
                amount: energy_i32(capability.amount(host)),
                capacity: energy_i32(capability.capacity(host)),
            });
        }
    }
    let moves = state.plan(&neighbours);
    let mut energy = state.energy;
    let moved = host
        .transaction(|host, tx| -> Result<i32, ()> {
            let mut moved = 0;
            for (index, face) in Direction::ALL.into_iter().enumerate() {
                let planned = moves[index];
                if planned.pull == 0 && planned.push == 0 {
                    continue;
                }
                let at = offset(pos, face);
                if planned.pull > 0
                    && let Some(capability) =
                        level.capability(&mut *host, &ENERGY, at, Some(face.opposite()))
                {
                    let got = energy_i32(capability.extract(host, tx, planned.pull as u32));
                    energy += got;
                    moved += got;
                }
                if planned.push > 0
                    && let Some(capability) =
                        level.capability(&mut *host, &ENERGY, at, Some(face.opposite()))
                {
                    let gave = energy_i32(capability.insert(host, tx, planned.push as u32));
                    energy -= gave;
                    moved += gave;
                }
            }
            Ok(moved)
        })
        .unwrap_or(0);
    state.energy = clamp_energy(energy, TRANSMITTER_CAPACITY);
    moved
}

/// The Manhattan distance between two positions: the distance the area loss is
/// charged over (upstream `BlockPos.distManhattan`).
fn manhattan(from: [i32; 3], to: [i32; 3]) -> i32 {
    let distance: i64 = (0..3)
        .map(|axis| (i64::from(to[axis]) - i64::from(from[axis])).abs())
        .sum();
    i32::try_from(distance).unwrap_or(i32::MAX)
}

/// Whether an energy handler would take energy at all (NeoForge
/// `canReceive`): the SDK has no such query, so one FE is offered in a
/// transaction that always aborts, leaving the world as it was.
fn would_receive(
    host: &mut dyn ServerHost,
    capability: &mod_api::Capability<dyn mod_api::EnergyHandler>,
) -> bool {
    let mut takes = false;
    let _: Result<(), ()> = host.transaction(|host, tx| {
        takes = capability.insert(host, tx, 1) == 1;
        Err(())
    });
    takes
}

/// The FE receiver at `at` and its room, if any side answers an energy
/// capability that can receive: upstream tries every `Direction` in turn.
fn receiver_at(
    host: &mut dyn ServerHost,
    level: LevelRef,
    at: [i32; 3],
) -> Option<(mod_api::Capability<dyn mod_api::EnergyHandler>, i32)> {
    for side in Direction::ALL {
        let Some(capability) = level.capability(&mut *host, &ENERGY, at, Some(side)) else {
            continue;
        };
        let room =
            energy_i32(capability.capacity(&mut *host)) - energy_i32(capability.amount(&mut *host));
        if room > 0 && would_receive(&mut *host, &capability) {
            return Some((capability, room));
        }
    }
    None
}

/// One tick of the transmitter's area scan (upstream `getBlocksToCharge` and
/// `providePower`): every FE receiver inside the saved radius whose block item
/// the filter passes takes up to [`TRANSMITTER_FE_PER_TICK`] out of the buffer,
/// the per-block loss destroyed on the way (`calculateLoss`). Returns how much
/// left the buffer.
fn charge_area(
    host: &mut dyn ServerHost,
    level: LevelRef,
    pos: [i32; 3],
    state: &mut Transmitter,
    filter: &[FilterEntry],
) -> i32 {
    let mut sent = 0;
    for at in state.area_positions(pos) {
        // Upstream tests the block's clone item against the filter before it
        // looks at the block's energy capability: a skipped block is never a
        // receiver, however much room it has.
        let Some(block) = level.block(&*host, at) else {
            continue;
        };
        let Some(item) = host.block_item(block) else {
            continue;
        };
        let id = item.id(&*host);
        if !state.filter.accepts(filter, id.as_str(), None) {
            continue;
        }
        // Upstream `getBlocksToCharge` separates transmitters into the balance
        // network: a scanned transmitter is never area-charged, it is balanced.
        if id.as_str() == TRANSMITTER {
            continue;
        }
        let Some((capability, room)) = receiver_at(&mut *host, level, at) else {
            continue;
        };
        let Some((send, receive)) = state.charge(manhattan(pos, at), room) else {
            continue;
        };
        let _ = host.transaction(|host, tx| {
            Ok::<u32, ()>(capability.insert(host, tx, u32::try_from(receive).unwrap_or(0)))
        });
        sent += send;
    }
    sent
}

/// One tick of upstream `balanceEnergy`: the Energy Transmitters the area scan
/// finds (itself first, then nearest first) share their total equally, the
/// remainder to the first members. Upstream sets each member storage's energy
/// directly; the ticking block entity is out of the world here, so its own
/// buffer is the local state while every peer is read and written through its
/// block entity's saved compound (the `/data merge block` route). Returns how
/// much FE the network moved.
fn balance_network(
    host: &mut dyn ServerHost,
    level: LevelRef,
    pos: [i32; 3],
    state: &mut Transmitter,
    filter: &[FilterEntry],
) -> i32 {
    let mut peers: Vec<(mod_api::BlockEntityRef, i32)> = Vec::new();
    for at in state.area_positions(pos) {
        let Some(block) = level.block(&*host, at) else {
            continue;
        };
        if block.id(&*host).as_str() != TRANSMITTER {
            continue;
        }
        let Some(item) = host.block_item(block) else {
            continue;
        };
        if !state.filter.accepts(filter, item.id(&*host).as_str(), None) {
            continue;
        }
        let Some(entity) = host.block_entity(level, at) else {
            continue;
        };
        let Some(data) = entity.data(&*host) else {
            continue;
        };
        peers.push((entity, read_int(&data, "energy")));
    }
    if peers.is_empty() {
        return 0;
    }
    let mut energies = Vec::with_capacity(peers.len() + 1);
    energies.push(state.energy);
    energies.extend(peers.iter().map(|(_, energy)| *energy));
    let targets = balanced_network(&energies);
    let Ok(writes) = host.transaction(|host, _tx| -> Result<i32, ()> {
        let mut moved = 0;
        for (index, (entity, energy)) in peers.iter().enumerate() {
            let target = targets[index + 1];
            if target == *energy {
                continue;
            }
            let mut patch = Compound::new();
            write_int(&mut patch, "energy", target);
            entity.merge_data(host, patch).map_err(|_| ())?;
            moved += (target - energy).max(0);
        }
        Ok(moved)
    }) else {
        return 0;
    };
    let mine = (targets[0] - energies[0]).max(0);
    state.energy = targets[0];
    writes + mine
}

/// One tick of upstream `drainFromSlot`: the machine slot's battery gives the
/// buffer up to `fePerTick` FE through its ITEM energy capability, after a
/// Pocket Generator has burnt its own fuel into itself. The ticking block
/// entity is out of the world, so the item runs in a scratch place
/// (`host.scratch_slots`, the route the fuel slot's container drain uses) and
/// the changed stack goes back to the slot. Returns the FE credited.
fn drain_machine_slot(
    host: &mut dyn ServerHost,
    state: &mut Transmitter,
    slot: &mut Option<mod_api::ItemStack>,
) -> i32 {
    let Some(stack) = slot.clone() else {
        return 0;
    };
    // Upstream `drainFromSlot` burns the Pocket Generator's own fuel into it
    // first, before the full-buffer check and the transfer. The burnt FE counts
    // as a change even when the buffer is full and takes nothing: the tick must
    // keep the item's own burn state then, not answer `Unchanged`.
    let (stack, burnt) = match burn_pocket(&*host, &stack) {
        Some((changed, made)) => {
            *slot = Some(changed.clone());
            (changed, made)
        }
        None => (stack, 0),
    };
    let drained = host.transaction(
        |host, tx| -> Result<(Option<mod_api::ItemStack>, i32), ()> {
            let place = host
                .scratch_slots(tx, stack.clone())
                .ok()
                .flatten()
                .ok_or(())?;
            let item = place.capability(host, &ITEM_ENERGY).ok_or(())?;
            let want = state.item_drain(energy_i32(item.amount(host)));
            let moved = energy_i32(item.extract(host, tx, u32::try_from(want).unwrap_or(0)));
            let (first, second) = host.scratch_take_slots(tx, &place).ok_or(())?;
            Ok((first.or(second), moved))
        },
    );
    match drained {
        Ok((changed, moved)) => {
            *slot = changed;
            state.credit(moved) + burnt
        }
        Err(()) => burnt,
    }
}

/// The filter's item list, read from the transmitter's nine filter slots: each
/// filled slot is one entry, its component patch keyed only when the filter
/// compares components (the patch is always read, so matching decides).
fn filter_entries(host: &dyn Host, items: &[Option<ItemStack>]) -> Vec<FilterEntry> {
    items
        .iter()
        .skip(FUEL_SLOT + 1)
        .take(FILTER_SLOTS)
        .flatten()
        .map(|stack| FilterEntry {
            item: stack.item().id(host).as_str().to_owned(),
            components: stack
                .components()
                .map(|patch| components_key(patch.as_nbt())),
        })
        .collect()
}

/// A component patch as one stable comparison key: its entries sorted, because
/// a compound's iteration order is not part of its value.
fn components_key(patch: &Compound) -> String {
    let mut parts: Vec<String> = patch
        .iter()
        .map(|(name, tag)| format!("{}={tag:?}", name.to_string_lossy()))
        .collect();
    parts.sort();
    parts.join(",")
}

/// The index of `face` in `Direction::ALL` (down, up, north, south, west, east):
/// the order the saved face keys, the info line and `push_out` use.
fn face_index(face: Direction) -> usize {
    Direction::ALL
        .into_iter()
        .position(|each| each == face)
        .unwrap_or(0)
}

/// Whether the block at `at` takes energy pushed through the face `from` (the
/// face of the receiver that looks back at the pusher).
///
/// Upstream's transmitter answers its energy capability only on the block's
/// `FACING` side; this pin's content block has no `facing` property, and slice
/// 11 made the six saved face modes the port's faces. So a Just Dire Things
/// transmitter accepts an external push only through a `both` face - `pull`
/// takes by its own pull, `push` only gives, `off` nothing at all - and every
/// other block is asked through its own capability.
fn receives_from(host: &dyn ServerHost, level: LevelRef, at: [i32; 3], from: Direction) -> bool {
    let Some(block) = level.block(host, at) else {
        return true;
    };
    if block.id(host).as_str() != TRANSMITTER {
        return true;
    }
    let Some(data) = host
        .block_entity(level, at)
        .and_then(|entity| entity.data(host))
    else {
        return true;
    };
    SideMode::from_ordinal(read_int(&data, &side_key(face_index(from)))) == SideMode::Both
}

/// One tick of upstream `providePowerAdjacent`: offer every adjacent FE handler
/// up to `per_neighbour` FE out of `energy`, draining in `Direction::ALL` order,
/// and deduct only what a receiver actually took. Returns how much left.
///
/// The ticking block entity is out of the world, so its own buffer is the
/// saved field `energy`; the neighbours are reached through their capabilities
/// in one transaction, as the Energy Transmitter does.
fn push_to_neighbours(
    host: &mut dyn ServerHost,
    level: LevelRef,
    pos: [i32; 3],
    energy: &mut i32,
    capacity: i32,
    per_neighbour: i32,
) -> i32 {
    let mut receivers = [None; 6];
    for (index, face) in Direction::ALL.into_iter().enumerate() {
        let at = offset(pos, face);
        if !receives_from(host, level, at, face.opposite()) {
            continue;
        }
        if let Some(capability) = level.capability(&mut *host, &ENERGY, at, Some(face.opposite())) {
            receivers[index] = Some(Neighbour {
                amount: energy_i32(capability.amount(host)),
                capacity: energy_i32(capability.capacity(host)),
            });
        }
    }
    let planned = push_out(*energy, per_neighbour, &receivers);
    let mut left = *energy;
    let moved = host
        .transaction(|host, tx| -> Result<i32, ()> {
            let mut moved = 0;
            for (index, face) in Direction::ALL.into_iter().enumerate() {
                if planned[index] == 0 {
                    continue;
                }
                let at = offset(pos, face);
                if let Some(capability) =
                    level.capability(&mut *host, &ENERGY, at, Some(face.opposite()))
                {
                    let gave = energy_i32(capability.insert(host, tx, planned[index] as u32));
                    left -= gave;
                    moved += gave;
                }
            }
            Ok(moved)
        })
        .unwrap_or(0);
    *energy = clamp_energy(left, capacity);
    moved
}

/// What the engine says one stack is worth as furnace fuel, `None` if it does
/// not burn (`ItemStack.getBurnTime(SMELTING) <= 0`).
fn fuel_of(host: &dyn ServerHost, stack: &mod_api::ItemStack) -> Option<Fuel> {
    let item = stack.item();
    let burn_time = host.item_burn_time(item)?;
    if burn_time <= 0 {
        return None;
    }
    Some(Fuel {
        burn_time: u32::try_from(burn_time).unwrap_or(0),
        speed_multiplier: speed_of(host, item),
    })
}

/// A fuel's own speed multiplier, as the item declares it in its
/// `minecraft:cooking_fuel` component (`speed_multiplier`, a Java float); vanilla
/// fuels declare none and are 1.0, which is what the runtime expects.
fn speed_of(host: &dyn ServerHost, item: mod_api::ItemKey) -> f32 {
    let Some(Tag::Compound(component)) = host.item_default_component(item, COOKING_FUEL) else {
        return 1.0;
    };
    let units: Vec<u16> = "speed_multiplier".encode_utf16().collect();
    match component.iter().find(|(name, _)| name.0 == units) {
        Some((_, Tag::Double(bits))) => f64::from_bits(*bits) as f32,
        Some((_, Tag::Float(bits))) => f32::from_bits(*bits),
        Some((_, Tag::Int(value))) => *value as f32,
        _ => 1.0,
    }
}

/// The level `invocation` executes in, from the dimension its source named.
fn level_of(host: &dyn ServerHost, invocation: &CommandInvocation) -> Option<LevelRef> {
    level_from(host, invocation.dimension)
}

fn level_from(host: &dyn ServerHost, dimension: DimensionKey) -> Option<LevelRef> {
    host.level(&dimension.id(host)?)
}

/// Which machine of this mod stands at a position.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Machine {
    /// The Simple Coal Generator (`generatort1`).
    Coal,
    /// The Simple Fuel Generator (`generatorfluidt1`).
    Fuel,
    /// The Energy Transmitter (`energytransmitter`).
    Transmitter,
    /// The Item Collector (`itemcollector`).
    Collector,
    /// The Simple Sensor (`sensort1`).
    Sensor,
    /// The Clicker (`clickert1`).
    Clicker,
    /// The Dropper (`droppert1`).
    Dropper,
}

impl Machine {
    /// The machine a block id names, if it is one of ours.
    fn from_block(id: &str) -> Option<Self> {
        match id {
            GENERATOR => Some(Self::Coal),
            FUEL_GENERATOR => Some(Self::Fuel),
            TRANSMITTER => Some(Self::Transmitter),
            COLLECTOR => Some(Self::Collector),
            SENSOR => Some(Self::Sensor),
            CLICKER => Some(Self::Clicker),
            DROPPER => Some(Self::Dropper),
            _ => None,
        }
    }

    /// The block entity type id this mod declares for it: the `id` a carried
    /// `minecraft:block_entity_data` payload is tagged with, which
    /// `TypedEntityData.loadInto` requires to match the entity it is placed as.
    fn type_id(self) -> &'static str {
        match self {
            Self::Coal => "justdirethings:generatort1",
            Self::Fuel => "justdirethings:generatorfluidt1",
            Self::Transmitter => "justdirethings:energytransmitter",
            Self::Collector => "justdirethings:itemcollector",
            Self::Sensor => "justdirethings:sensort1",
            Self::Clicker => "justdirethings:clickert1",
            Self::Dropper => "justdirethings:droppert1",
        }
    }

    /// Its block item, once `register` resolved it.
    fn item(self) -> Option<ItemKey> {
        match self {
            Self::Coal => GENERATOR_ITEM.get().copied(),
            Self::Fuel => FUEL_GENERATOR_ITEM.get().copied(),
            Self::Transmitter => TRANSMITTER_ITEM.get().copied(),
            Self::Collector => COLLECTOR_ITEM.get().copied(),
            Self::Sensor => SENSOR_ITEM.get().copied(),
            Self::Clicker => CLICKER_ITEM.get().copied(),
            Self::Dropper => DROPPER_ITEM.get().copied(),
        }
    }
}

/// The machine at `pos` and its block entity, if that is what stands there.
fn machine_at(
    host: &dyn ServerHost,
    level: LevelRef,
    pos: [i32; 3],
) -> Option<(Machine, mod_api::BlockEntityRef)> {
    let id = level.block(host, pos)?.id(host);
    let machine = Machine::from_block(id.as_str())?;
    Some((machine, host.block_entity(level, pos)?))
}

/// The `minecraft:block_entity_data` payload a broken machine's item carries:
/// the block entity's own saved data, tagged with its type id (`loadInto` loads
/// a payload only when its `id` names the block entity it is placed as).
fn carried_data(saved: &Compound, type_id: &str) -> Compound {
    let mut payload = saved.clone();
    payload.insert("id".into(), Tag::String(type_id.into()));
    payload
}

/// The component patch that puts `saved` on a dropped machine's item.
fn entity_patch(saved: &Compound, type_id: &str) -> Compound {
    let mut patch = Compound::new();
    patch.insert(
        BLOCK_ENTITY_DATA.into(),
        Tag::Compound(carried_data(saved, type_id)),
    );
    patch
}

/// Whether a broken machine's saved data is worth carrying: its settings are
/// not a fresh machine's (upstream `isDefaultSettings`), or its fuel slot holds
/// something. Upstream drops the slot's contents as items beside the block;
/// this port carries the whole block entity payload on the block item, so the
/// contents come back when it is placed - and are never both dropped and kept.
fn carries(machine: Machine, saved: &Compound) -> bool {
    let slot = matches!(tag_of(saved, "Items"), Some(Tag::List(items)) if !items.is_empty());
    slot || match machine {
        Machine::Coal => state_of(saved).carries_settings(),
        Machine::Fuel => fuel_state_of(saved).carries_settings(),
        Machine::Transmitter => transmitter_state_of(saved).carries_settings(),
        // The collector's buffer is a container slot: the engine scatters it
        // on removal (nothing is carried on the block item), and its only
        // setting, the radius, is a harness value.
        Machine::Collector => false,
        Machine::Sensor => sensor_settings_of(saved).carries_settings(),
        Machine::Clicker => clicker_settings_of(saved).carries_settings(),
        Machine::Dropper => dropper_settings_of(saved).carries_settings(),
    }
}

/// Whether applying `patch` would change anything in `data`.
fn differs(data: &Compound, patch: &Compound) -> bool {
    patch.iter().any(|(key, value)| {
        data.iter()
            .find(|(name, _)| name.0 == key.0)
            .is_none_or(|(_, held)| held != value)
    })
}

/// A machine's item: a placed machine keeps the settings its item carries
/// (`BlockItemExtension.onBlockPlacedBy`, after vanilla applied the item's
/// `minecraft:block_entity_data`), clamped to what this build can hold.
struct MachineItemPart;

#[mod_api::horizon_part]
impl ItemPart for MachineItemPart {
    fn on_block_placed_by(&self, host: &mut dyn ServerHost, event: &mut OnBlockPlacedByEvent<'_>) {
        // A dispenser has no placer, hence no level to read the placed block
        // from; the save readers already clamp on every tick, so nothing can
        // outlive the next tick there anyway.
        let Some(player) = event.placer else {
            return;
        };
        let Some(level) = player.level(&*host) else {
            return;
        };
        let Some(block) = level.block(&*host, event.pos) else {
            return;
        };
        let Some(machine) = Machine::from_block(block.id(&*host).as_str()) else {
            return;
        };
        let Some(entity) = host.block_entity(level, event.pos) else {
            return;
        };
        let Some(data) = entity.data(&*host) else {
            return;
        };
        let mut clamped = Compound::new();
        match machine {
            Machine::Coal => {
                let mut state = state_of(&data);
                state.normalise();
                store(&mut clamped, &state);
            }
            Machine::Fuel => {
                let mut state = fuel_state_of(&data);
                state.normalise();
                store_fuel(&mut clamped, &state);
            }
            Machine::Transmitter => {
                let mut state = transmitter_state_of(&data);
                state.normalise();
                store_transmitter(&mut clamped, &state);
            }
            // The collector's radius is a harness value and its slot contents
            // are vanilla container data: nothing to clamp here.
            Machine::Collector => {}
            Machine::Sensor => {
                let mut settings = sensor_settings_of(&data);
                settings.normalise();
                store_sensor(&mut clamped, &settings);
            }
            Machine::Clicker => {
                let mut settings = clicker_settings_of(&data);
                settings.normalise();
                store_clicker(&mut clamped, &settings);
            }
            Machine::Dropper => {
                let mut settings = dropper_settings_of(&data);
                settings.normalise();
                store_dropper(&mut clamped, &settings);
            }
        }
        if differs(&data, &clamped) {
            let _ = entity.merge_data(host, clamped);
        }
    }
}

/// The Pocket Generator's item behaviour (slice 21, gap 5): its own burn while
/// carried and its menu.
struct PocketItemPart;

#[mod_api::horizon_part]
impl ItemPart for PocketItemPart {
    /// Upstream `PocketGenerator.inventoryTick`: a carried pocket generator
    /// burns its fuel into itself. The toggle that can switch it off defaults
    /// on upstream; this port has no toggle, so it is always on. The stack is
    /// written through its live inventory slot.
    fn inventory_tick(&self, host: &mut dyn ServerHost, event: &mut InventoryTickEvent<'_>) {
        let Some(player) = host.players().acting_player() else {
            return;
        };
        let place = ItemPlace::PlayerSlot {
            player: player.uuid(),
            slot: event.slot,
        };
        let Some((changed, _)) = burn_pocket(&*host, event.stack) else {
            return;
        };
        let _ = host.transaction(|host, tx| {
            Ok::<bool, ()>(place.edit(host, tx, |stack| *stack = changed.clone()))
        });
    }

    /// Upstream `PocketGenerator.use`: a right-click opens its menu. The pin
    /// has no item-menu screen type, so the port opens a one-row chest menu
    /// whose slot 0 is the item's container slot.
    fn use_item(
        &self,
        host: HostSide<'_>,
        event: &mut UseItemEvent<'_>,
    ) -> Option<InteractionResult> {
        let HostSide::Server(server) = host else {
            // Both sides consume the click, as upstream's SUCCESS does.
            return Some(InteractionResult::Success);
        };
        if event.hand != Hand::Main {
            return None;
        }
        let mut items: Vec<Option<ItemStack>> = vec![None; usize::from(POCKET_MENU_ROWS) * 9];
        items[POCKET_FUEL_SLOT] = container_slot(&*server, event.stack, POCKET_FUEL_SLOT);
        let opened = server.open_menu(
            event.player,
            POCKET_MENU_ROWS,
            Text::literal("Pocket Generator"),
            items,
            MenuReplace::CloseFirst,
        );
        match opened {
            Ok(Some(window)) => {
                pocket_menus()
                    .lock()
                    .expect("the pocket menu table is held for one short step")
                    .insert((event.player, window));
                Some(InteractionResult::Success)
            }
            _ => None,
        }
    }
}

/// A compound's value by key. The SDK's `Compound` is keyed by a type it does
/// not export, so keys are matched by their UTF-16 units.
fn compound_value<'a>(compound: &'a Compound, key: &str) -> Option<&'a Tag> {
    let units: Vec<u16> = key.encode_utf16().collect();
    compound
        .iter()
        .find(|(name, _)| name.0 == units)
        .map(|(_, value)| value)
}

/// A component's value from a stack's patch.
fn component_value(stack: &ItemStack, id: &str) -> Option<Tag> {
    compound_value(stack.components()?.as_nbt(), id).cloned()
}

/// One item container slot of `stack`: the game's `ItemStack` slots live in
/// its `minecraft:container` component as a list of `{slot, item}` compounds.
fn container_slot(host: &dyn Host, stack: &ItemStack, slot: usize) -> Option<ItemStack> {
    let Some(Tag::List(entries)) = component_value(stack, CONTAINER) else {
        return None;
    };
    let want = i32::try_from(slot).ok()?;
    entries.iter().find_map(|entry| {
        let Tag::Compound(entry) = entry else {
            return None;
        };
        if !matches!(compound_value(entry, "slot"), Some(Tag::Int(at)) if *at == want) {
            return None;
        }
        let Tag::Compound(item) = compound_value(entry, "item")? else {
            return None;
        };
        ItemStack::from_saved_nbt(host, item)
    })
}

/// `stack` with item container slot `slot` set to `item` (cleared by `None`),
/// the other slots kept.
fn with_container_slot(
    host: &dyn Host,
    stack: &ItemStack,
    slot: usize,
    item: Option<&ItemStack>,
) -> ItemStack {
    let mut changed = stack.clone();
    let mut entries: Vec<Tag> = match component_value(stack, CONTAINER) {
        Some(Tag::List(entries)) => entries,
        _ => Vec::new(),
    };
    let want = i32::try_from(slot).unwrap_or(0);
    entries.retain(|entry| {
        let Tag::Compound(at) = entry else {
            return true;
        };
        match compound_value(at, "slot") {
            Some(Tag::Int(index)) => *index != want,
            _ => true,
        }
    });
    if let Some(item) = item
        && let Some(data) = item.to_saved_nbt(host)
    {
        let mut entry = Compound::new();
        write_int(&mut entry, "slot", want);
        entry.insert("item".into(), Tag::Compound(data));
        entries.push(Tag::Compound(entry));
    }
    let mut patch = Compound::new();
    patch.insert(CONTAINER.into(), Tag::List(entries));
    let _ = changed.apply_components(&patch);
    changed
}

/// The burn state a pocket generator's components carry.
fn pocket_of(stack: &ItemStack) -> Pocket {
    let mut pocket = Pocket::default();
    if let Some(Tag::Compound(component)) = component_value(stack, POCKET_BURN) {
        pocket.counter = read_int(&component, POCKET_COUNTER);
        pocket.max_burn = read_int(&component, POCKET_MAXBURN);
        pocket.fuel_multiplier = read_int(&component, POCKET_FUELMULT);
    }
    pocket.normalise();
    pocket
}

/// Adds a pocket generator's burn state to a component patch.
fn store_pocket(pocket: &Pocket, patch: &mut Compound) {
    let mut component = Compound::new();
    write_int(&mut component, POCKET_COUNTER, pocket.counter);
    write_int(&mut component, POCKET_MAXBURN, pocket.max_burn);
    write_int(&mut component, POCKET_FUELMULT, pocket.fuel_multiplier);
    patch.insert(POCKET_BURN.into(), Tag::Compound(component));
}

/// One upstream `PocketGenerator.tryBurn` on `stack`: the fuel in its container
/// slot burns a tick into its own buffer when the buffer has room for the whole
/// tick (`forceReceiveEnergy` bypasses the no-receive rule). Returns the
/// changed stack and the FE added, `None` when nothing burnt.
fn burn_pocket(host: &dyn ServerHost, stack: &ItemStack) -> Option<(ItemStack, i32)> {
    let energy = item_energy(stack).unwrap_or(0);
    let mut pocket = pocket_of(stack);
    let mut fuel = container_slot(host, stack, POCKET_FUEL_SLOT);
    let made = pocket.try_burn(POCKET_CAPACITY - energy, &mut || {
        let held = fuel.clone()?;
        let value = fuel_of(host, &held)?;
        // Upstream initBurn consumes one item, or its crafting remainder.
        fuel = if held.count() > 1 {
            let mut kept = held.clone();
            kept.set_count(held.count() - 1).ok()?;
            Some(kept)
        } else {
            host.item_crafting_remainder(&held)
        };
        Some(value)
    });
    if made == 0 {
        return None;
    }
    let mut changed = with_container_slot(host, stack, POCKET_FUEL_SLOT, fuel.as_ref());
    let mut patch = Compound::new();
    patch.insert(
        POCKET_ENERGY.into(),
        Tag::Int((energy + made).clamp(0, POCKET_CAPACITY)),
    );
    store_pocket(&pocket, &mut patch);
    changed.apply_components(&patch).ok()?;
    Some((changed, made))
}

/// Whether two stacks are the same item with the same components, without an
/// `ItemStack` equality (the SDK has none).
fn same_stack(host: &dyn Host, first: Option<&ItemStack>, second: Option<&ItemStack>) -> bool {
    match (first, second) {
        (None, None) => true,
        (Some(first), Some(second)) => first.to_nbt(host) == second.to_nbt(host),
        _ => false,
    }
}

/// Writes a pocket menu's fuel slot into the held Pocket Generator's container
/// component: the menu is only a view, the item is the storage.
fn sync_pocket_fuel(host: &mut dyn ServerHost, uuid: u128, window: i32) {
    let Some(menu) = host.menu(uuid, window) else {
        return;
    };
    let fuel = menu.slot(&*host, POCKET_FUEL_SLOT).flatten();
    let hand = ItemPlace::PlayerHand {
        player: uuid,
        hand: Hand::Main,
    };
    let Some(stack) = hand.stack(host) else {
        return;
    };
    if stack.item().id(&*host).as_str() != POCKET_GENERATOR {
        return;
    }
    let held = container_slot(&*host, &stack, POCKET_FUEL_SLOT);
    if same_stack(&*host, held.as_ref(), fuel.as_ref()) {
        return;
    }
    let changed = with_container_slot(&*host, &stack, POCKET_FUEL_SLOT, fuel.as_ref());
    let _ = host.transaction(|host, tx| {
        Ok::<bool, ()>(hand.edit(host, tx, |stack| *stack = changed.clone()))
    });
}

/// One pickup click (`mode 0`) in the pocket menu: vanilla's pickup between
/// the clicked menu slot and the cursor - take all (left) or one (right),
/// place all or one, top up a like stack, or swap on a left click into a
/// different kind. Executed here because the pin's `menu_clicked` moves
/// nothing itself.
fn pickup_menu_click(host: &mut dyn ServerHost, menu: MenuRef, index: usize, right: bool) {
    let slot_place = ItemPlace::MenuSlot { menu, slot: index };
    let cursor_place = menu.cursor();
    let carried = menu.carried(&*host).flatten();
    let held = menu.slot(&*host, index).flatten();
    match (held, carried) {
        (Some(stack), None) => {
            let amount = if right { 1 } else { stack.count() };
            let _ = move_place_stack(host, &slot_place, &cursor_place, amount);
        }
        (None, Some(stack)) => {
            let amount = if right { 1 } else { stack.count() };
            let _ = move_place_stack(host, &cursor_place, &slot_place, amount);
        }
        (Some(_), Some(stack)) => {
            let amount = if right { 1 } else { stack.count() };
            if move_place_stack(host, &cursor_place, &slot_place, amount) == 0 && !right {
                swap_places(host, &cursor_place, &slot_place);
            }
        }
        (None, None) => {}
    }
}

/// Moves up to `amount` of `from`'s stack to `to` in one transaction; what
/// did not fit goes back to `from`. Returns what landed.
fn move_place_stack(
    host: &mut dyn ServerHost,
    from: &ItemPlace,
    to: &ItemPlace,
    amount: u32,
) -> u32 {
    if amount == 0 {
        return 0;
    }
    let Some(resource) = from.resource(host) else {
        return 0;
    };
    host.transaction(|host, tx| {
        let got = from.extract(host, tx, &resource, amount);
        if got == 0 {
            return Ok::<u32, ()>(0);
        }
        let went = to.insert(host, tx, &resource, got);
        if went < got {
            let _ = from.insert(host, tx, &resource, got - went);
        }
        Ok(went)
    })
    .unwrap_or(0)
}

/// Exchanges two places' stacks in one transaction.
fn swap_places(host: &mut dyn ServerHost, first: &ItemPlace, second: &ItemPlace) {
    let Some(second_resource) = second.resource(host) else {
        let _ = move_place_stack(host, first, second, u32::MAX);
        return;
    };
    let _ = host.transaction(|host, tx| {
        let from_second = second.extract(host, tx, &second_resource, u32::MAX);
        let first_resource = first.resource(host);
        let from_first = first_resource
            .as_ref()
            .map_or(0, |resource| first.extract(host, tx, resource, u32::MAX));
        let mut back = 0;
        if let Some(resource) = &first_resource {
            back = second.insert(host, tx, resource, from_first);
        }
        let into_first = first.insert(host, tx, &second_resource, from_second);
        if into_first < from_second {
            let _ = second.insert(host, tx, &second_resource, from_second - into_first);
        }
        if back < from_first
            && let Some(resource) = &first_resource
        {
            let _ = first.insert(host, tx, resource, from_first - back);
        }
        Ok::<(), ()>(())
    });
}

fn stack_line(host: &dyn ServerHost, stack: Option<mod_api::ItemStack>) -> String {
    match stack {
        Some(stack) => format!("{} x{}", stack.item().id(host), stack.count()),
        None => "empty".to_owned(),
    }
}

/// The FE a battery stack carries in its energy component, if it has one.
fn item_energy(stack: &mod_api::ItemStack) -> Option<i32> {
    let patch = stack.components()?.as_nbt();
    let units: Vec<u16> = POCKET_ENERGY.encode_utf16().collect();
    match patch.iter().find(|(name, _)| name.0 == units) {
        Some((_, Tag::Int(fe))) => Some((*fe).clamp(0, POCKET_CAPACITY)),
        _ => None,
    }
}

/// A machine's status line. `t=` is the world game time, so a harness can tell
/// a fresh reply from a stale one.
fn status_text(host: &dyn ServerHost, level: LevelRef, pos: [i32; 3]) -> String {
    let Some((machine, entity)) = machine_at(host, level, pos) else {
        return NO_BLOCK.to_owned();
    };
    let Some(nbt) = entity.data(host) else {
        return NO_BLOCK.to_owned();
    };
    let time = level.game_time(host).unwrap_or(0);
    match machine {
        Machine::Coal => {
            let state = state_of(&nbt);
            let fuel = entity.item_slot(host, FUEL_SLOT as u32).ok().flatten();
            format!(
                "Simple Coal Generator at {},{},{}: {}/{} FE (burning {}, fe {} of {}, \
                 burn {}/{}, multiplier {}, mode {}, fuel {}, t={})",
                pos[0],
                pos[1],
                pos[2],
                state.energy,
                CAPACITY,
                state.burning(),
                state.fe_remaining,
                state.max_burn.saturating_mul(state.fe_per_tick()),
                state.burn_remaining,
                state.max_burn,
                state.fuel_multiplier,
                state.redstone.mode.name(),
                stack_line(host, fuel),
                time
            )
        }
        Machine::Fuel => {
            let state = fuel_state_of(&nbt);
            let fuel = entity.item_slot(host, FUEL_SLOT as u32).ok().flatten();
            format!(
                "Simple Fuel Generator at {},{},{}: {}/{} FE (tank {} {}/{}, mode {}, fuel {}, t={})",
                pos[0],
                pos[1],
                pos[2],
                state.energy,
                FUEL_CAPACITY,
                state.tank.fluid.as_deref().unwrap_or("empty"),
                state.tank.amount,
                TANK_CAPACITY,
                state.redstone.mode.name(),
                stack_line(host, fuel),
                time
            )
        }
        Machine::Transmitter => {
            let state = transmitter_state_of(&nbt);
            let listed: Vec<String> = (FUEL_SLOT + 1..=FUEL_SLOT + FILTER_SLOTS)
                .filter_map(|index| entity.item_slot(host, index as u32).ok().flatten())
                .map(|stack| stack.item().id(host).as_str().to_owned())
                .collect();
            let filter = state.filter.describe(&listed);
            // The machine slot and, for a battery, the FE it still carries and
            // its burn: the item half of the drain, readable beside the buffer.
            let slot = match entity.item_slot(host, FUEL_SLOT as u32).ok().flatten() {
                Some(stack) => {
                    let id = stack.item().id(host);
                    let mut line = format!("{id} x{}", stack.count());
                    if let Some(fe) = item_energy(&stack) {
                        line.push_str(&format!(" fe={fe}/{POCKET_CAPACITY}"));
                    }
                    if id.as_str() == POCKET_GENERATOR {
                        let pocket = pocket_of(&stack);
                        let fuel = container_slot(host, &stack, POCKET_FUEL_SLOT);
                        line.push_str(&format!(
                            " burn {}/{} mult {} worth {} pocket {}",
                            pocket.counter,
                            pocket.max_burn,
                            pocket.fuel_multiplier,
                            pocket.worth(),
                            stack_line(host, fuel),
                        ));
                    }
                    line
                }
                None => "empty".to_owned(),
            };
            format!(
                "Energy Transmitter at {},{},{}: {}/{} FE (sides down={} up={} north={} south={} \
                 west={} east={}, mode {}, area {}, filter {filter}, slot {slot}, t={})",
                pos[0],
                pos[1],
                pos[2],
                state.energy,
                TRANSMITTER_CAPACITY,
                state.sides[0].name(),
                state.sides[1].name(),
                state.sides[2].name(),
                state.sides[3].name(),
                state.sides[4].name(),
                state.sides[5].name(),
                state.redstone.mode.name(),
                state.radius,
                time
            )
        }
        Machine::Collector => {
            let slot = entity.item_slot(host, COLLECTOR_SLOT as u32).ok().flatten();
            format!(
                "Item Collector at {},{},{}: slot {}, radius {}, t={}",
                pos[0],
                pos[1],
                pos[2],
                stack_line(host, slot),
                collector_radius(&nbt),
                time
            )
        }
        Machine::Sensor => {
            let settings = sensor_settings_of(&nbt);
            let filter = match entity.item_slot(host, SENSOR_SLOT as u32).ok().flatten() {
                Some(stack) => stack.item().id(host),
                None => "none".to_owned(),
            };
            let emit = runtime::count_meets(settings.sensed, settings.amount, settings.equality);
            format!(
                "Simple Sensor at {},{},{}: sensed {}, target {}, amount {}, equality {}, \
                 strong {}, emit {}, filter {filter}, radius {}, t={}",
                pos[0],
                pos[1],
                pos[2],
                settings.sensed,
                settings.target.name(),
                settings.amount,
                runtime::equality_name(settings.equality),
                settings.strong,
                emit,
                settings.radius,
                time
            )
        }
        Machine::Clicker => {
            let settings = clicker_settings_of(&nbt);
            let slot = entity.item_slot(host, CLICKER_SLOT as u32).ok().flatten();
            format!(
                "Clicker at {},{},{}: clicked {}, last {}, click {}, target {}, sneak {}, \
                 face {}, redstone {}, slot {}, t={}",
                pos[0],
                pos[1],
                pos[2],
                settings.clicked,
                read_text(&nbt, "last", "none"),
                settings.mode.name(),
                settings.target.name(),
                settings.sneaking,
                runtime::face_name(settings.face),
                settings.redstone.mode.name(),
                stack_line(host, slot),
                time
            )
        }
        Machine::Dropper => {
            let settings = dropper_settings_of(&nbt);
            let slot = entity.item_slot(host, DROPPER_SLOT as u32).ok().flatten();
            format!(
                "Simple Dropper at {},{},{}: dropped {}, drop {} delay {}, face {}, \
                 mode {}, slot {}, t={}",
                pos[0],
                pos[1],
                pos[2],
                settings.dropped,
                settings.drop_count,
                settings.pickup_delay,
                runtime::face_name(settings.face),
                settings.redstone.mode.name(),
                stack_line(host, slot),
                time
            )
        }
    }
}

/// `/justdirethings set` (a harness control, not upstream gameplay): write the
/// stored FE, clamped to the machine's capacity; what was stored. `None` where
/// the block is not ours.
fn set_energy(
    host: &mut dyn ServerHost,
    invocation: &CommandInvocation,
    pos: [i32; 3],
    energy: i32,
) -> Option<i32> {
    let level = level_of(host, invocation)?;
    let (machine, entity) = machine_at(host, level, pos)?;
    let capacity = match machine {
        Machine::Coal => CAPACITY,
        Machine::Fuel => FUEL_CAPACITY,
        Machine::Transmitter => TRANSMITTER_CAPACITY,
        Machine::Collector | Machine::Sensor | Machine::Clicker | Machine::Dropper => return None,
    };
    let after = clamp_energy(energy, capacity);
    let mut data = Compound::new();
    write_int(&mut data, "energy", after);
    entity.merge_data(host, data).ok()?;
    Some(after)
}

/// `/justdirethings mode` (a harness control standing in for upstream's GUI
/// button): write the saved `redstoneMode`, as upstream's `setRedstoneSettings`
/// does. `None` where the block is not ours.
fn set_mode(
    host: &mut dyn ServerHost,
    invocation: &CommandInvocation,
    pos: [i32; 3],
    mode: RedstoneMode,
) -> Option<()> {
    let level = level_of(host, invocation)?;
    let (_, entity) = machine_at(host, level, pos)?;
    let mut data = Compound::new();
    write_int(&mut data, "redstoneMode", mode.ordinal());
    entity.merge_data(host, data).ok()?;
    Some(())
}

/// `/justdirethings fluid` (a harness control): write the fuel generator's tank,
/// clamped to its capacity. `None` where the block has no tank.
fn set_tank(
    host: &mut dyn ServerHost,
    invocation: &CommandInvocation,
    pos: [i32; 3],
    fluid: &str,
    amount: i32,
) -> Option<()> {
    let level = level_of(host, invocation)?;
    let (machine, entity) = machine_at(host, level, pos)?;
    if machine != Machine::Fuel {
        return None;
    }
    let mut data = Compound::new();
    let mut tank = Tank::new();
    tank.insert(fluid, amount);
    write_tank(&mut data, &tank);
    entity.merge_data(host, data).ok()?;
    Some(())
}

/// The face a command's `<side:word>` names, in `Direction::ALL`'s order (down,
/// up, north, south, west, east).
fn side_index(name: &str) -> Option<usize> {
    match name {
        "down" => Some(0),
        "up" => Some(1),
        "north" => Some(2),
        "south" => Some(3),
        "west" => Some(4),
        "east" => Some(5),
        _ => None,
    }
}

/// `/justdirethings side` (a harness control standing in for the transmitter's
/// GUI settings): write one face's mode, or all six for `all`. `None` where the
/// block is not a transmitter.
fn set_side(
    host: &mut dyn ServerHost,
    invocation: &CommandInvocation,
    pos: [i32; 3],
    face: &str,
    mode: SideMode,
) -> Option<()> {
    let level = level_of(host, invocation)?;
    let (machine, entity) = machine_at(host, level, pos)?;
    if machine != Machine::Transmitter {
        return None;
    }
    let mut state = transmitter_state_of(&entity.data(host)?);
    match face {
        "all" => state.sides = [mode; 6],
        other => state.sides[side_index(other)?] = mode,
    }
    let mut data = Compound::new();
    for (index, mode) in state.sides.iter().enumerate() {
        write_int(&mut data, &side_key(index), mode.ordinal());
    }
    entity.merge_data(host, data).ok()?;
    Some(())
}

/// `/justdirethings area` (a harness control standing in for the
/// transmitter's and the sensor's GUI setting): write the saved scan radius,
/// clamped to upstream's cap. `None` where the block has no area.
fn set_area(
    host: &mut dyn ServerHost,
    invocation: &CommandInvocation,
    pos: [i32; 3],
    radius: i32,
) -> Option<i32> {
    let level = level_of(host, invocation)?;
    let (machine, entity) = machine_at(host, level, pos)?;
    let mut data = Compound::new();
    let radius = match machine {
        Machine::Transmitter => {
            let radius = radius.clamp(0, TRANSMITTER_MAX_RADIUS);
            write_int(&mut data, "area", radius);
            radius
        }
        Machine::Sensor => {
            let radius = radius.clamp(0, SENSOR_MAX_RADIUS);
            write_int(&mut data, "radius", radius);
            radius
        }
        _ => return None,
    };
    entity.merge_data(host, data).ok()?;
    Some(radius)
}

/// A command's `<flag:word>` as a flag: `true` or `false`, case-insensitively.
fn parse_bool(word: &str) -> Option<bool> {
    match word.to_ascii_lowercase().as_str() {
        "true" => Some(true),
        "false" => Some(false),
        _ => None,
    }
}

/// `/justdirethings filter` (a harness control standing in for the
/// transmitter's and the sensor's GUI allowlist and compare-NBT toggles):
/// write the two saved `FilterData` flags. `None` where the block has no
/// filter.
fn set_filter(
    host: &mut dyn ServerHost,
    invocation: &CommandInvocation,
    pos: [i32; 3],
    allowlist: bool,
    compare_nbt: bool,
) -> Option<()> {
    let level = level_of(host, invocation)?;
    let (machine, entity) = machine_at(host, level, pos)?;
    if !matches!(machine, Machine::Transmitter | Machine::Sensor) {
        return None;
    }
    let mut data = Compound::new();
    write_bool(&mut data, "allowlist", allowlist);
    write_bool(&mut data, "compareNBT", compare_nbt);
    entity.merge_data(host, data).ok()?;
    Some(())
}

/// `/justdirethings sensor` (a harness control standing in for the sensor's
/// GUI settings): write the target, the count comparison and the strong
/// flag. `None` where the block is not a sensor.
fn set_sensor(
    host: &mut dyn ServerHost,
    invocation: &CommandInvocation,
    pos: [i32; 3],
    target: SenseTarget,
    amount: i32,
    equality: i32,
    strong: bool,
) -> Option<()> {
    let level = level_of(host, invocation)?;
    let (machine, entity) = machine_at(host, level, pos)?;
    if machine != Machine::Sensor {
        return None;
    }
    let mut data = Compound::new();
    write_int(&mut data, "senseTarget", target.ordinal());
    write_int(&mut data, "senseAmount", amount.max(0));
    write_int(&mut data, "equality", equality.clamp(0, 2));
    write_bool(&mut data, "strongSignal", strong);
    entity.merge_data(host, data).ok()?;
    Some(())
}

/// `/justdirethings clicker` (a harness control standing in for the clicker's
/// GUI settings): write the click mode, the target, the sneak flag and the
/// facing. `None` where the block is not a clicker.
fn set_clicker(
    host: &mut dyn ServerHost,
    invocation: &CommandInvocation,
    pos: [i32; 3],
    mode: ClickMode,
    target: ClickTarget,
    sneaking: bool,
    face: i32,
) -> Option<()> {
    let level = level_of(host, invocation)?;
    let (machine, entity) = machine_at(host, level, pos)?;
    if machine != Machine::Clicker {
        return None;
    }
    let mut data = Compound::new();
    write_int(&mut data, "clickType", mode.ordinal());
    write_int(&mut data, "clickTarget", target.ordinal());
    write_bool(&mut data, "sneaking", sneaking);
    write_int(&mut data, "facing", runtime::face_of(face) as i32);
    entity.merge_data(host, data).ok()?;
    Some(())
}

/// `/justdirethings dropper` (a harness control standing in for the dropper's
/// GUI settings): write the drop count, the pick-up delay and the facing,
/// clamped to what this build holds. `None` where the block is not a dropper.
fn set_dropper(
    host: &mut dyn ServerHost,
    invocation: &CommandInvocation,
    pos: [i32; 3],
    drop_count: i32,
    pickup_delay: i32,
    face: i32,
) -> Option<(i32, i32)> {
    let level = level_of(host, invocation)?;
    let (machine, entity) = machine_at(host, level, pos)?;
    if machine != Machine::Dropper {
        return None;
    }
    let mut settings = dropper_settings_of(&entity.data(&*host)?);
    settings.drop_count = drop_count;
    settings.pickup_delay = pickup_delay;
    settings.face = face;
    settings.normalise();
    let mut data = Compound::new();
    store_dropper(&mut data, &settings);
    entity.merge_data(host, data).ok()?;
    Some((settings.drop_count, settings.pickup_delay))
}

/// `/justdirethings energy` (a harness control standing in for the pocket
/// generator's own menu, gap 5): write the FE of the item in a machine's machine
/// slot, clamped to the battery's capacity. `None` where the block is not ours or
/// its slot holds no item.
fn set_item_energy(
    host: &mut dyn ServerHost,
    invocation: &CommandInvocation,
    pos: [i32; 3],
    amount: i32,
) -> Option<i32> {
    let level = level_of(host, invocation)?;
    let (_, entity) = machine_at(host, level, pos)?;
    let mut stack = entity.item_slot(host, FUEL_SLOT as u32).ok().flatten()?;
    let after = amount.clamp(0, POCKET_CAPACITY);
    let mut patch = Compound::new();
    patch.insert(POCKET_ENERGY.into(), Tag::Int(after));
    stack.apply_components(&patch).ok()?;
    host.transaction(|host, tx| {
        entity.set_item_slot(host, tx, FUEL_SLOT as u32, Some(stack.clone()))
    })
    .ok()?;
    Some(after)
}

/// The level whose block entities the server ticks now: a block-entity tick is
/// not told its level, so the level in place answers.
fn in_place_level(host: &dyn ServerHost) -> Option<LevelRef> {
    host.levels()
        .list_levels()
        .into_iter()
        .find(|level| level.in_place(host))
}

fn feedback(host: &mut dyn ServerHost, line: String) {
    let _ = host.commands().feedback(Text::literal(line));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_energy_set_control_is_operator_only() {
        let commands = declared_commands();
        let set = commands
            .iter()
            .find(|command| command.usage.starts_with("justdirethings set"))
            .expect("the set usage is declared");
        assert_eq!(
            set.level, 2,
            "set writes another block's energy and must be an operator command"
        );
        let info = commands
            .iter()
            .find(|command| command.usage.starts_with("justdirethings info"))
            .expect("the info usage is declared");
        assert_eq!(info.level, 0, "info only reads");
    }

    #[test]
    fn a_player_acts_only_within_reach() {
        assert!(
            within_reach([0.5, 100.0, 3.5], [0, 100, 0]),
            "3.6 blocks away"
        );
        assert!(
            !within_reach([30.5, 100.0, 3.5], [0, 100, 0]),
            "30 blocks away"
        );
        assert!(
            !within_reach([0.5, 130.0, 0.5], [0, 100, 0]),
            "30 blocks up"
        );
    }

    #[test]
    fn the_redstone_mode_control_is_operator_only() {
        let commands = declared_commands();
        let mode = commands
            .iter()
            .find(|command| command.usage.starts_with("justdirethings mode"))
            .expect("the mode usage is declared");
        assert_eq!(
            mode.level, 2,
            "mode writes another block's saved state and must be an operator command"
        );
        assert!(
            mode.usage.contains("<mode:word>") && mode.usage.contains("<pos:block_pos>"),
            "the usage names a word mode and a block position: {}",
            mode.usage
        );
    }

    #[test]
    fn the_item_energy_control_is_operator_only() {
        let commands = declared_commands();
        let energy = commands
            .iter()
            .find(|command| command.usage.starts_with("justdirethings energy"))
            .expect("the energy usage is declared");
        assert_eq!(
            energy.level, 2,
            "energy writes another block's slot item and must be an operator command"
        );
        assert!(
            energy.usage.contains("<amount:integer>") && energy.usage.contains("<pos:block_pos>"),
            "the usage names an amount and a position: {}",
            energy.usage
        );
    }

    #[test]
    fn a_player_below_level_two_may_not_administer() {
        use mod_api::PermissionLevel::{Admins, All, Gamemasters, Moderators, Owners};
        assert!(!may_administer(Some(All)));
        assert!(!may_administer(Some(Moderators)));
        assert!(may_administer(Some(Gamemasters)));
        assert!(may_administer(Some(Admins)));
        assert!(may_administer(Some(Owners)));
        assert!(may_administer(None), "the console and command blocks pass");
    }

    #[test]
    fn the_tank_control_is_operator_only() {
        let commands = declared_commands();
        let fluid = commands
            .iter()
            .find(|command| command.usage.starts_with("justdirethings fluid"))
            .expect("the fluid usage is declared");
        assert_eq!(
            fluid.level, 2,
            "fluid writes another block's saved tank and must be an operator command"
        );
        assert!(
            fluid.usage.contains("<fluid:word>")
                && fluid.usage.contains("<amount:integer>")
                && fluid.usage.contains("<pos:block_pos>"),
            "the usage names a fluid, an amount and a position: {}",
            fluid.usage
        );
    }

    #[test]
    fn a_fluid_word_reads_as_a_namespaced_id() {
        assert_eq!(
            fluid_id("refined_t2_fluid"),
            "justdirethings:refined_t2_fluid"
        );
        assert_eq!(fluid_id("water"), "minecraft:water");
        assert_eq!(fluid_id("lava"), "minecraft:lava");
    }

    #[test]
    fn the_side_control_is_operator_only() {
        let commands = declared_commands();
        let side = commands
            .iter()
            .find(|command| command.usage.starts_with("justdirethings side"))
            .expect("the side usage is declared");
        assert_eq!(
            side.level, 2,
            "side writes another block's saved state and must be an operator command"
        );
        assert!(
            side.usage.contains("<side:word>")
                && side.usage.contains("<mode:word>")
                && side.usage.contains("<pos:block_pos>"),
            "the usage names a side, a mode and a position: {}",
            side.usage
        );
    }

    #[test]
    fn the_six_faces_follow_directions_order() {
        // Direction::ALL is down, up, north, south, west, east - the order the
        // saved `side0..side5` keys and the info line use. The step each face
        // moves is the check: a swapped pair would move the wrong way.
        let names = ["down", "up", "north", "south", "west", "east"];
        let steps = [
            [0, -1, 0],
            [0, 1, 0],
            [0, 0, -1],
            [0, 0, 1],
            [-1, 0, 0],
            [1, 0, 0],
        ];
        for (index, face) in Direction::ALL.into_iter().enumerate() {
            assert_eq!(side_index(names[index]), Some(index));
            assert_eq!(
                offset([0, 0, 0], face),
                steps[index],
                "{} is not Direction::ALL[{index}]",
                names[index]
            );
        }
        assert_eq!(side_index("all"), None, "all is handled before the index");
        assert_eq!(side_index("silly"), None);
    }

    #[test]
    fn the_carried_payload_is_tagged_with_the_block_entity_id() {
        let mut saved = Compound::new();
        write_int(&mut saved, "energy", 1234);
        let payload = carried_data(&saved, "justdirethings:generatort1");
        assert_eq!(
            tag_of(&payload, "id"),
            Some(&Tag::String("justdirethings:generatort1".into())),
            "loadInto matches the payload's id to the entity it is placed as"
        );
        assert_eq!(
            read_int(&payload, "energy"),
            1234,
            "the saved data rides along"
        );
        assert_eq!(tag_of(&saved, "id"), None, "the save itself is not mutated");
    }

    #[test]
    fn the_component_patch_carries_the_payload_as_block_entity_data() {
        let saved = Compound::new();
        let patch = entity_patch(&saved, "justdirethings:energytransmitter");
        assert!(matches!(
            tag_of(&patch, BLOCK_ENTITY_DATA),
            Some(Tag::Compound(_))
        ));
    }

    #[test]
    fn every_machine_names_its_own_block_entity_type() {
        for (machine, id) in [
            (Machine::Coal, "justdirethings:generatort1"),
            (Machine::Fuel, "justdirethings:generatorfluidt1"),
            (Machine::Transmitter, "justdirethings:energytransmitter"),
            (Machine::Collector, "justdirethings:itemcollector"),
            (Machine::Sensor, "justdirethings:sensort1"),
            (Machine::Clicker, "justdirethings:clickert1"),
            (Machine::Dropper, "justdirethings:droppert1"),
        ] {
            assert_eq!(machine.type_id(), id);
            assert_eq!(Machine::from_block(id), Some(machine));
        }
        assert_eq!(Machine::from_block("minecraft:furnace"), None);
    }

    #[test]
    fn a_doctored_value_is_a_difference_but_the_same_value_is_not() {
        let mut data = Compound::new();
        write_int(&mut data, "energy", 5);
        let mut same = Compound::new();
        write_int(&mut same, "energy", 5);
        assert!(!differs(&data, &same), "nothing to clamp means no write");
        let mut over = Compound::new();
        write_int(&mut over, "energy", 9);
        assert!(
            differs(&data, &over),
            "a clamped value must be written back"
        );
        let mut absent = Compound::new();
        write_int(&mut absent, "feRemaining", 1);
        assert!(differs(&data, &absent), "a key the data lacks is a change");
    }
}
