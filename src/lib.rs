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
    BlockEntityTicksEvent, BlockPart, ClientHost, Command, CommandArgumentValue, CommandInvocation,
    Compound, DimensionKey, Direction, ENERGY, Flow, Hooks, Host, InteractionResult, ItemKey,
    ItemPart, LevelHost, LevelRef, MenuContainer, MenuPart, MenuSlotPickupEvent,
    MenuSlotRulesEvent, ModContainer, ModEnergyBuffer, ModFluidTanks, OnBlockPlacedByEvent,
    RegisterCommandsEvent, Registrar, RegistrationContext, RunModCommandEvent, Screen,
    ScreenDrawEvent, ScreenEvent, ServerHost, Tag, Text, UseItemOnEvent, fluid_util,
};
use mod_api::{
    FluidResource, FluidStack, HostTransaction, ITEM_FLUIDS, ItemPlace, ItemResource, ItemStack,
    ResourceHandler, Transaction, WorldFluid,
};
use runtime::{
    BUCKET_VOLUME, CAPACITY, FUEL_CAPACITY, FUEL_PUSH_PER_NEIGHBOUR, FilterEntry, FilterSettings,
    Fuel, FuelGenerator, Generator, Neighbour, PUSH_PER_NEIGHBOUR, RedstoneControl, RedstoneMode,
    SideMode, TANK_CAPACITY, TRANSMITTER_CAPACITY, TRANSMITTER_FE_PER_TICK, TRANSMITTER_MAX_RADIUS,
    Tank, Transmitter, clamp_energy, container_drain, fuel_menu_amount, fuel_menu_data, menu_data,
    menu_energy, persists, push_out,
};
use std::sync::OnceLock;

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
        let moved = if active {
            match in_place_level(host) {
                Some(level) => {
                    let faces = move_through_faces(host, level, event.pos, &mut state);
                    let area = charge_area(host, level, event.pos, &mut state, &entries);
                    faces + area
                }
                None => 0,
            }
        } else {
            0
        };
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
                let radius = (*radius).clamp(0, TRANSMITTER_MAX_RADIUS);
                match set_area(host, invocation, pos, radius) {
                    Some(()) => feedback(host, format!("Area radius set to {radius}.")),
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
            _ => Flow::Continue,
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
}

impl Machine {
    /// The machine a block id names, if it is one of ours.
    fn from_block(id: &str) -> Option<Self> {
        match id {
            GENERATOR => Some(Self::Coal),
            FUEL_GENERATOR => Some(Self::Fuel),
            TRANSMITTER => Some(Self::Transmitter),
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
        }
    }

    /// Its block item, once `register` resolved it.
    fn item(self) -> Option<ItemKey> {
        match self {
            Self::Coal => GENERATOR_ITEM.get().copied(),
            Self::Fuel => FUEL_GENERATOR_ITEM.get().copied(),
            Self::Transmitter => TRANSMITTER_ITEM.get().copied(),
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
        }
        if differs(&data, &clamped) {
            let _ = entity.merge_data(host, clamped);
        }
    }
}

fn stack_line(host: &dyn ServerHost, stack: Option<mod_api::ItemStack>) -> String {
    match stack {
        Some(stack) => format!("{} x{}", stack.item().id(host), stack.count()),
        None => "empty".to_owned(),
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
            format!(
                "Energy Transmitter at {},{},{}: {}/{} FE (sides down={} up={} north={} south={} \
                 west={} east={}, mode {}, area {}, filter {filter}, t={})",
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
/// transmitter's GUI setting): write the saved scan radius, clamped to
/// upstream's cap. `None` where the block is not a transmitter.
fn set_area(
    host: &mut dyn ServerHost,
    invocation: &CommandInvocation,
    pos: [i32; 3],
    radius: i32,
) -> Option<()> {
    let level = level_of(host, invocation)?;
    let (machine, entity) = machine_at(host, level, pos)?;
    if machine != Machine::Transmitter {
        return None;
    }
    let mut data = Compound::new();
    write_int(&mut data, "area", radius.clamp(0, TRANSMITTER_MAX_RADIUS));
    entity.merge_data(host, data).ok()?;
    Some(())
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
/// transmitter GUI's allowlist and compare-NBT toggles): write the two saved
/// `FilterData` flags. `None` where the block is not a transmitter.
fn set_filter(
    host: &mut dyn ServerHost,
    invocation: &CommandInvocation,
    pos: [i32; 3],
    allowlist: bool,
    compare_nbt: bool,
) -> Option<()> {
    let level = level_of(host, invocation)?;
    let (machine, entity) = machine_at(host, level, pos)?;
    if machine != Machine::Transmitter {
        return None;
    }
    let mut data = Compound::new();
    write_bool(&mut data, "allowlist", allowlist);
    write_bool(&mut data, "compareNBT", compare_nbt);
    entity.merge_data(host, data).ok()?;
    Some(())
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
