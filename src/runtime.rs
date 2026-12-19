// Pure machine logic for Just Dire Things slice 1: the Simple Coal Generator.
//
// This file is both the standalone Cargo library and the injected
// `crate::game::justdirethings` module. It has no game types: the hook glue in
// `support.rs` turns a block entity, its fuel slot and the engine's
// `minecraft:cooking_fuel` values into the small values used here.
//
// Numbers are upstream 1.5.7's defaults (`Config.generatorT1Config`); see
// `FINDINGS.md` for the derivation.

/// The generator's buffer (`GENERATOR_T1_MAX_FE`, default 1,000,000 FE).
pub const CAPACITY: i32 = 1_000_000;
/// FE made per burn tick of fuel (`GENERATOR_T1_FE_PER_FUEL_TICK`, default 15).
pub const FE_PER_FUEL_TICK: i32 = 15;
/// The burn-speed multiplier from the config (`GENERATOR_T1_BURN_SPEED_MULTIPLIER`,
/// default 4): the burn time is divided by it and the output multiplied by it.
pub const BURN_SPEED_MULTIPLIER: i32 = 4;

/// One fuel item as the engine describes it: its burn time in ticks and the
/// `speed_multiplier` of its `minecraft:cooking_fuel` component.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Fuel {
    pub burn_time: u32,
    pub speed_multiplier: f32,
}

/// Energy clamped into a buffer.
#[must_use]
pub fn clamp_energy(energy: i32, capacity: i32) -> i32 {
    energy.clamp(0, capacity.max(0))
}

/// Upstream's `getBurnSpeedMultiplier`: the config's multiplier times the
/// fuel's own integer multiplier (vanilla fuel is 1, Primal Coal is 2).
#[must_use]
pub fn burn_speed(fuel_multiplier: i32) -> i32 {
    BURN_SPEED_MULTIPLIER.saturating_mul(fuel_multiplier.max(1))
}

/// The generator's saved state, keyed as upstream saves it (`energy`,
/// `feRemaining`, `burnRemaining`, `maxBurn`, `fuelBurnMultiplier`, plus the
/// redstone control's `redstoneMode`, `pulsed` and `receivingRedstone`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Generator {
    pub energy: i32,
    pub fe_remaining: i32,
    pub burn_remaining: i32,
    pub max_burn: i32,
    pub fuel_multiplier: i32,
    /// Upstream `RedstoneControlData`: the mode and the signal state it reads.
    pub redstone: RedstoneControl,
}

impl Default for Generator {
    fn default() -> Self {
        Self {
            energy: 0,
            fe_remaining: 0,
            burn_remaining: 0,
            max_burn: 0,
            fuel_multiplier: 1,
            redstone: RedstoneControl::default(),
        }
    }
}

impl Generator {
    /// The empty generator.
    #[must_use]
    #[allow(
        dead_code,
        reason = "pure API: the glue builds the state from NBT, and the game build does not compile the tests"
    )]
    pub fn new() -> Self {
        Self::default()
    }

    /// Upstream's gate: fuel burns only with some room in the buffer.
    #[must_use]
    pub fn room(&self) -> i32 {
        (CAPACITY - self.energy).max(0)
    }

    /// True while a fuel item is being burned (upstream's `feRemaining > 0`).
    #[must_use]
    pub fn burning(&self) -> bool {
        self.fe_remaining > 0
    }

    /// FE this tick would produce at the current fuel's speed.
    #[must_use]
    pub fn fe_per_tick(&self) -> i32 {
        FE_PER_FUEL_TICK.saturating_mul(burn_speed(self.fuel_multiplier))
    }

    /// Load one fuel item when no FE is left to burn. `next_fuel` takes the
    /// next item out of the slot and answers what it is worth, `None` when the
    /// slot is empty or holds something that does not burn.
    pub fn load_fuel(&mut self, next_fuel: &mut impl FnMut() -> Option<Fuel>) -> bool {
        if self.fe_remaining > 0 {
            return false;
        }
        self.max_burn = 0;
        self.burn_remaining = 0;
        if self.room() <= 0 {
            return false;
        }
        let Some(fuel) = next_fuel() else {
            return false;
        };
        if fuel.burn_time == 0 {
            return false;
        }
        // Upstream keeps an integer multiplier; the engine's value is a float
        // (vanilla 1.0, Primal Coal 2.0), so round it.
        self.fuel_multiplier = fuel.speed_multiplier.max(1.0).round() as i32;
        let speed = burn_speed(self.fuel_multiplier);
        self.fe_remaining =
            i32::try_from(i64::from(fuel.burn_time).saturating_mul(i64::from(FE_PER_FUEL_TICK)))
                .unwrap_or(i32::MAX);
        self.max_burn = (fuel.burn_time / u32::try_from(speed).unwrap_or(1)) as i32;
        self.burn_remaining = self.max_burn.saturating_add(1);
        true
    }

    /// One server tick: burn, then store what the buffer takes. Returns the FE
    /// stored this tick.
    ///
    /// `active` is upstream's `isActiveRedstone()`, asked where upstream asks it:
    /// once to start a burn and once to top the tick up when a burn ends inside
    /// it. It is a closure, not a `bool`, because `PULSE` spends its latch on
    /// each call — a `bool` would let one pulse pay twice.
    pub fn tick(
        &mut self,
        active: &mut impl FnMut() -> bool,
        mut next_fuel: impl FnMut() -> Option<Fuel>,
    ) -> i32 {
        if active() && !self.burning() {
            self.load_fuel(&mut next_fuel);
        }
        if !self.burning() {
            return 0;
        }
        let per_tick = self.fe_per_tick();
        let stored = per_tick.min(self.fe_remaining).min(self.room()).max(0);
        if stored > 0 {
            self.energy += stored;
            self.fe_remaining -= stored;
        }
        self.burn_remaining = self.burn_remaining.saturating_sub(1);
        let mut produced = stored;
        if !self.burning() && active() {
            // The burn ended inside this tick: upstream loads the next item and
            // tops the tick up, so output does not stutter between fuels — but
            // only while the gate allows it, which is why `active` is asked here
            // too (in `PULSE` the latch is already spent, so no top-up).
            self.load_fuel(&mut next_fuel);
            if stored < per_tick {
                let extra = (per_tick - stored)
                    .min(self.fe_remaining)
                    .min(self.room())
                    .max(0);
                if extra > 0 {
                    self.energy += extra;
                    self.fe_remaining -= extra;
                }
                produced += extra;
                self.burn_remaining = self.burn_remaining.saturating_sub(1);
            }
        }
        produced
    }

    /// Clamp what was read back from a save into a valid state.
    pub fn normalise(&mut self) {
        self.energy = clamp_energy(self.energy, CAPACITY);
        self.fe_remaining = self.fe_remaining.max(0);
        self.burn_remaining = self.burn_remaining.max(0);
        self.max_burn = self.max_burn.max(0);
        self.fuel_multiplier = self.fuel_multiplier.max(1);
    }

    /// Whether the machine holds anything a fresh one does not, so a broken
    /// one's item must carry it (the inverse of upstream `isDefaultSettings`):
    /// the buffer, the burn in progress, the fuel's multiplier and the
    /// redstone control's saved state.
    #[must_use]
    pub fn carries_settings(&self) -> bool {
        *self != Self::default()
    }
}

// --- the Simple Fuel Generator (slice 8, gap 3) ---

/// The Fuel Generator's buffer (`GENERATOR_FLUID_T1_MAX_FE`, default 5,000,000 FE).
pub const FUEL_CAPACITY: i32 = 5_000_000;
/// Its tank (`GeneratorFluidT1BE.getMaxMB`): 4,000 mB, four buckets.
pub const TANK_CAPACITY: i32 = 4_000;
/// FE one mB of Blaze Ember (`refined_t2_fluid`) is worth
/// (`FUEL_TIER2_FE_PER_MB`, default 450).
pub const FUEL_TIER2_FE_PER_MB: i32 = 450;
/// FE one mB of Voidflame (`refined_t3_fluid`) is worth (`FUEL_TIER3_FE_PER_MB`, 1,300).
pub const FUEL_TIER3_FE_PER_MB: i32 = 1_300;
/// FE one mB of Eclipse Ember (`refined_t4_fluid`) is worth (`FUEL_TIER4_FE_PER_MB`, 4,000).
pub const FUEL_TIER4_FE_PER_MB: i32 = 4_000;

/// What one mB of `fluid` is worth as generator fuel: upstream's `RefinedFuel`
/// interface, which only the four refined fuels implement. `None` for every
/// other fluid - water, lava, the *unrefined* fuels - which the tank may hold
/// but the generator never burns.
#[must_use]
pub fn fe_per_mb(fluid: &str) -> Option<i32> {
    match fluid {
        "justdirethings:refined_t2_fluid" => Some(FUEL_TIER2_FE_PER_MB),
        "justdirethings:refined_t3_fluid" => Some(FUEL_TIER3_FE_PER_MB),
        "justdirethings:refined_t4_fluid" => Some(FUEL_TIER4_FE_PER_MB),
        _ => None,
    }
}

/// A bucket (`FluidType.BUCKET_VOLUME`): what one fluid container hands over.
pub const BUCKET_VOLUME: i32 = 1000;

/// How much of a container's `held` mB of `fluid` the tank takes this tick:
/// upstream `handleItemStack`'s move - at most one bucket, only the fluid the
/// tank already holds (or any into an empty one), and only what still fits, so
/// a container is never half-emptied into a tank that cannot take it all.
#[must_use]
pub fn container_drain(tank: &Tank, fluid: &str, held: i32) -> i32 {
    if held <= 0 {
        return 0;
    }
    if tank.amount > 0 && tank.fluid.as_deref() != Some(fluid) {
        return 0;
    }
    held.min(BUCKET_VOLUME).min(tank.room())
}

/// A machine's single tank: the fluid it holds (by id) and how many mB.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Tank {
    /// The fluid's id, `None` when the tank is empty.
    pub fluid: Option<String>,
    /// How much of it, in mB.
    pub amount: i32,
}

impl Tank {
    /// An empty tank.
    #[must_use]
    #[allow(
        dead_code,
        reason = "pure API: the glue builds the tank from NBT, and the game build does not compile the tests"
    )]
    pub fn new() -> Self {
        Self::default()
    }

    /// Whether it holds nothing.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.amount <= 0
    }

    /// Room left for more fluid.
    #[must_use]
    pub fn room(&self) -> i32 {
        (TANK_CAPACITY - self.amount).max(0)
    }

    /// NeoForge's `FluidTank.fill`: `amount` of `fluid` go in when the tank is
    /// empty or holds the same fluid, up to its capacity. How much went in.
    pub fn insert(&mut self, fluid: &str, amount: i32) -> i32 {
        if amount <= 0 {
            return 0;
        }
        if self.amount > 0 && self.fluid.as_deref() != Some(fluid) {
            return 0;
        }
        let taken = amount.min(self.room());
        if taken > 0 {
            self.fluid = Some(fluid.to_owned());
            self.amount += taken;
        }
        taken
    }

    /// Take up to `amount` out, as `FluidTank.drain`: what was drained.
    pub fn extract(&mut self, amount: i32) -> i32 {
        let taken = amount.clamp(0, self.amount.max(0));
        self.amount -= taken;
        if self.amount <= 0 {
            *self = Self::default();
        }
        taken
    }

    /// Clamp what was read back from a save into a valid tank.
    pub fn normalise(&mut self) {
        self.amount = self.amount.clamp(0, TANK_CAPACITY);
        if self.amount == 0 || self.fluid.is_none() {
            *self = Self::default();
        }
    }
}

/// The Fuel Generator's saved state: upstream's `energy`, the tank, and the
/// redstone control's three keys.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FuelGenerator {
    pub energy: i32,
    pub tank: Tank,
    pub redstone: RedstoneControl,
}

impl FuelGenerator {
    /// The empty generator.
    #[must_use]
    #[allow(
        dead_code,
        reason = "pure API: the glue builds the state from NBT, and the game build does not compile the tests"
    )]
    pub fn new() -> Self {
        Self::default()
    }

    /// Room in the buffer.
    #[must_use]
    pub fn room(&self) -> i32 {
        (FUEL_CAPACITY - self.energy).max(0)
    }

    /// One server tick, as upstream's `doGenerate`: while the redstone gate
    /// allows it and the tank holds a fuel, drain exactly one mB and store the
    /// FE it is worth - but only when the whole worth fits in the buffer
    /// (`canInsertEnergy` is asked for the full amount). Returns the FE made.
    pub fn tick(&mut self, active: bool) -> i32 {
        if !active || self.tank.is_empty() {
            return 0;
        }
        let Some(fluid) = self.tank.fluid.as_deref() else {
            return 0;
        };
        let Some(worth) = fe_per_mb(fluid) else {
            return 0;
        };
        if worth <= 0 || self.room() < worth {
            return 0;
        }
        self.tank.extract(1);
        self.energy += worth;
        worth
    }

    /// Clamp what was read back from a save into a valid state.
    pub fn normalise(&mut self) {
        self.energy = clamp_energy(self.energy, FUEL_CAPACITY);
        self.tank.normalise();
    }

    /// Whether the machine holds anything a fresh one does not, so a broken
    /// one's item must carry it (the inverse of upstream `isDefaultSettings`):
    /// the buffer, the tank and the redstone control.
    #[must_use]
    pub fn carries_settings(&self) -> bool {
        *self != Self::default()
    }
}

/// Upstream `MiscHelpers.RedstoneMode`: what a machine reads before it burns.
///
/// The order is upstream's, because the ordinal is the saved value: `IGNORED`,
/// `LOW`, `HIGH`, `PULSE` (`MiscHelpers.java`), confirmed by the jar's four GUI
/// button textures `redstone{ignore,low,high,pulse}.png`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum RedstoneMode {
    /// Run whatever the signal says (upstream's default).
    #[default]
    Ignored,
    /// Run while no neighbour powers the machine.
    Low,
    /// Run while a neighbour powers the machine.
    High,
    /// Run one burn per rising edge of the signal.
    Pulse,
}

impl RedstoneMode {
    /// Every mode, in the order upstream saves them.
    pub const ALL: [Self; 4] = [Self::Ignored, Self::Low, Self::High, Self::Pulse];

    /// The ordinal upstream saves as `redstoneMode`.
    #[must_use]
    pub fn ordinal(self) -> i32 {
        match self {
            Self::Ignored => 0,
            Self::Low => 1,
            Self::High => 2,
            Self::Pulse => 3,
        }
    }

    /// The mode a saved ordinal names. Upstream indexes an array and would throw
    /// on a value out of range; a save that holds one falls back to the default
    /// rather than refusing to load the block.
    #[must_use]
    pub fn from_ordinal(ordinal: i32) -> Self {
        match ordinal {
            1 => Self::Low,
            2 => Self::High,
            3 => Self::Pulse,
            _ => Self::Ignored,
        }
    }

    /// The mode's name, for the status line and the harness command.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Ignored => "ignored",
            Self::Low => "low",
            Self::High => "high",
            Self::Pulse => "pulse",
        }
    }

    /// The mode a command's `<mode:word>` names, case-insensitively.
    #[must_use]
    pub fn parse(text: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|mode| mode.name().eq_ignore_ascii_case(text))
    }
}

/// Upstream `RedstoneControlData`: the chosen mode, whether a neighbour powers the
/// machine, and the latched pulse `PULSE` is waiting to spend.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RedstoneControl {
    pub mode: RedstoneMode,
    pub receiving: bool,
    pub pulsed: bool,
}

impl RedstoneControl {
    /// Upstream `evaluateRedstone`: note whether a neighbour powers the machine,
    /// and latch one pulse on a rising edge in `PULSE` mode.
    pub fn sample(&mut self, powered: bool) {
        if self.mode == RedstoneMode::Pulse && !self.receiving && powered {
            self.pulsed = true;
        }
        self.receiving = powered;
    }

    /// Upstream `isActiveRedstone`: whether the machine may run this time it is
    /// asked. `PULSE` *spends* its latch here, so one rising edge buys one call.
    pub fn active(&mut self) -> bool {
        match self.mode {
            RedstoneMode::Ignored => true,
            RedstoneMode::Low => !self.receiving,
            RedstoneMode::High => self.receiving,
            RedstoneMode::Pulse => std::mem::take(&mut self.pulsed),
        }
    }
}

/// Whether a tick's payload must be kept, or may be discarded: upstream's
/// `setChanged` guard, as the block entity reply expresses it.
///
/// A tick that produced nothing, pulled no fuel and pushed no FE has nothing to
/// say about the machine — unless it moved the redstone control, which is part
/// of the same saved state. A discarded falling edge means the next rising edge
/// is never seen, and `PULSE` then burns nothing again.
#[must_use]
pub fn persists(
    produced: i32,
    pulled: u32,
    pushed: i32,
    before: RedstoneControl,
    after: RedstoneControl,
) -> bool {
    produced != 0 || pulled != 0 || pushed != 0 || before != after
}

// --- the generator's menu (slice 14, gap 2) ---

/// The four data slots the Simple Coal Generator's menu syncs, in upstream's
/// order (`GeneratorT1BE.poweredMachineData`): the energy's low 16 bits, the
/// energy above them, the burn's ticks left and the burn's full length.
///
/// A data slot crosses the network as vanilla's 16-bit short, which is why
/// upstream splits the energy; `burnRemaining` and `maxBurn` fit one short.
#[must_use]
pub fn menu_data(energy: i32, burn_remaining: i32, max_burn: i32) -> [i32; 4] {
    [energy & 0xFFFF, energy >> 16, burn_remaining, max_burn]
}

/// The energy the two energy data slots carry back, as a screen reading the
/// menu's values reassembles it: the low slot unsigned, the high slot above.
#[must_use]
pub fn menu_energy(data: &[i32]) -> i32 {
    let low = data.first().copied().unwrap_or(0) & 0xFFFF;
    let high = data.get(1).copied().unwrap_or(0);
    low | (high << 16)
}

// --- the fuel generator's menu (slice 15, gap 2) ---

/// The five data slots the Simple Fuel Generator's menu syncs, in upstream's
/// order: `PoweredMachineContainerData`'s energy pair, then
/// `FluidContainerData`'s fluid id and amount pair.
///
/// A data slot crosses the network as vanilla's 16-bit short, which is why
/// upstream splits the energy and the amount into two slots each; the fluid id
/// is one short.
#[must_use]
pub fn fuel_menu_data(energy: i32, tank: &Tank) -> [i32; 5] {
    [
        energy & 0xFFFF,
        energy >> 16,
        fluid_data_id(tank.fluid.as_deref()),
        tank.amount & 0xFFFF,
        tank.amount >> 16,
    ]
}

/// The tank amount the two tank data slots carry back, as a screen reading the
/// menu's values reassembles it: the low slot unsigned, the high slot above.
#[must_use]
pub fn fuel_menu_amount(data: &[i32]) -> i32 {
    let low = data.get(3).copied().unwrap_or(0) & 0xFFFF;
    let high = data.get(4).copied().unwrap_or(0);
    low | (high << 16)
}

/// The fluid id slot's value for a tank fluid: 0 for an empty tank, otherwise
/// a stable 15-bit FNV-1a of the fluid's registry name.
///
/// Upstream sends `BuiltInRegistries.FLUID.getId(fluid)`, the numeric registry
/// id. The pin exposes a fluid's name from its key but no numeric id, so the
/// port derives one from the name: stable for a fluid across runs, distinct for
/// the fluids this mod carries, and opaque to the client exactly as upstream's
/// registry id is (the screen shows it as a number).
#[must_use]
pub fn fluid_data_id(fluid: Option<&str>) -> i32 {
    let Some(fluid) = fluid else {
        return 0;
    };
    let mut hash: u32 = 0x811c_9dc5;
    for unit in fluid.encode_utf16() {
        hash ^= u32::from(unit);
        hash = hash.wrapping_mul(0x0100_0193);
    }
    let id = (hash & 0x7FFF) as i32;
    if id == 0 { 1 } else { id }
}

// --- the Energy Transmitter (slice 11, gap 4) ---

/// The transmitter's buffer (`ENERGY_TRANSMITTER_T1_MAX_RF`, default 1,000,000 FE).
pub const TRANSMITTER_CAPACITY: i32 = 1_000_000;
/// The most FE one tick moves out of a source and into a sink
/// (`ENERGY_TRANSMITTER_T1_RF_PER_TICK`, default 1,000; the port shares the
/// budget across the faces rather than paying it per face).
pub const TRANSMITTER_FE_PER_TICK: i32 = 1_000;
/// The widest area the transmitter scans on one axis (`AreaAffectingBE`'s
/// `maxRadius`, a double capped at 5 upstream).
pub const TRANSMITTER_MAX_RADIUS: i32 = 5;
/// The energy lost per block travelled, in percent
/// (`ENERGY_TRANSMITTER_T1_LOSS_PER_BLOCK`, default 1.0).
pub const TRANSMITTER_LOSS_PER_BLOCK: i32 = 1;

/// What the transmitter does through one face.
///
/// Upstream has no per-face editor: its energy capability answers on the
/// block's `facing` side only, and its GUI edits redstone, area and filter.
/// This content block has no `facing` property at the pin, so the faces are
/// the port's settings instead, saved beside the buffer.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SideMode {
    /// Pull from a neighbour that offers energy, push into one that takes it.
    #[default]
    Both,
    /// Only pull.
    Pull,
    /// Only push.
    Push,
    /// Nothing.
    Off,
}

impl SideMode {
    /// Every mode, in the order the save stores them.
    pub const ALL: [Self; 4] = [Self::Both, Self::Pull, Self::Push, Self::Off];

    /// The saved value.
    #[must_use]
    pub fn ordinal(self) -> i32 {
        match self {
            Self::Both => 0,
            Self::Pull => 1,
            Self::Push => 2,
            Self::Off => 3,
        }
    }

    /// The mode a saved value names; an unknown one reads as the default.
    #[must_use]
    pub fn from_ordinal(ordinal: i32) -> Self {
        match ordinal {
            1 => Self::Pull,
            2 => Self::Push,
            3 => Self::Off,
            _ => Self::Both,
        }
    }

    /// The name the info line and the harness command use.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Both => "both",
            Self::Pull => "pull",
            Self::Push => "push",
            Self::Off => "off",
        }
    }

    /// The mode a command's `<mode:word>` names, case-insensitively.
    #[must_use]
    pub fn parse(text: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|mode| mode.name().eq_ignore_ascii_case(text))
    }

    /// Whether the face pulls this tick.
    #[must_use]
    pub fn pulls(self) -> bool {
        matches!(self, Self::Both | Self::Pull)
    }

    /// Whether the face pushes this tick.
    #[must_use]
    pub fn pushes(self) -> bool {
        matches!(self, Self::Both | Self::Push)
    }
}

/// A neighbour as the glue read it through one face: the energy it holds and
/// the capacity of its buffer.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Neighbour {
    pub amount: i32,
    pub capacity: i32,
}

/// What one face moves in a tick.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Move {
    pub pull: i32,
    pub push: i32,
}

/// The Energy Transmitter's saved state: its buffer, the redstone control,
/// the six faces in `Direction::ALL`'s order (down, up, north, south, west,
/// east), the area radius its scan uses (`AreaAffectingBE`) and the filter's
/// two saved flags (`FilterableBE`'s `FilterData`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Transmitter {
    pub energy: i32,
    pub redstone: RedstoneControl,
    pub sides: [SideMode; 6],
    /// The scan radius on every axis, `0..=TRANSMITTER_MAX_RADIUS` (upstream
    /// keeps three radii and an offset; this port carries one radius and
    /// upstream's default `y` offset of +1).
    pub radius: i32,
    /// Whether the filter's item list is an allowlist and whether it compares
    /// components; the list itself is the block entity's nine filter slots.
    pub filter: FilterSettings,
}

impl Transmitter {
    /// The empty transmitter.
    #[must_use]
    #[allow(
        dead_code,
        reason = "pure API: the glue builds the state from NBT, and the game build does not compile the tests"
    )]
    pub fn new() -> Self {
        Self::default()
    }

    /// Room in the buffer.
    #[must_use]
    #[allow(
        dead_code,
        reason = "pure API: the glue plans from what the host reports, and the game build does not compile the tests"
    )]
    pub fn room(&self) -> i32 {
        (TRANSMITTER_CAPACITY - self.energy).max(0)
    }

    /// What each face moves this tick, from what the glue read of its neighbours.
    ///
    /// Pulls are planned first, into a virtual buffer, then pushes out of it,
    /// so a push never spends energy the tick has not pulled yet. The two
    /// budgets are separate (`maxReceive` and `maxExtract` are in upstream),
    /// and a face that pulled does not push back in the same tick.
    #[must_use]
    pub fn plan(&self, neighbours: &[Option<Neighbour>; 6]) -> [Move; 6] {
        let mut moves = [Move::default(); 6];
        let mut buffer = self.energy;
        let mut pull_budget = TRANSMITTER_FE_PER_TICK;
        for (index, mode) in self.sides.iter().enumerate() {
            if !mode.pulls() || pull_budget == 0 {
                continue;
            }
            let Some(neighbour) = neighbours[index] else {
                continue;
            };
            let want = neighbour
                .amount
                .max(0)
                .min(pull_budget)
                .min((TRANSMITTER_CAPACITY - buffer).max(0));
            if want > 0 {
                moves[index].pull = want;
                buffer += want;
                pull_budget -= want;
            }
        }
        let mut push_budget = TRANSMITTER_FE_PER_TICK;
        for (index, mode) in self.sides.iter().enumerate() {
            if !mode.pushes() || push_budget == 0 || moves[index].pull > 0 {
                continue;
            }
            let Some(neighbour) = neighbours[index] else {
                continue;
            };
            let want = buffer
                .max(0)
                .min(push_budget)
                .min((neighbour.capacity - neighbour.amount).max(0));
            if want > 0 {
                moves[index].push = want;
                buffer -= want;
                push_budget -= want;
            }
        }
        moves
    }

    /// The positions the area scan visits, nearest first: the block's box
    /// inflated by the saved radius on every axis, shifted up by upstream's
    /// default `y` offset of 1 (`AreaAffectingData`), the block itself
    /// excluded.
    #[must_use]
    pub fn area_positions(&self, origin: [i32; 3]) -> Vec<[i32; 3]> {
        // The AABB starts at the block's box (one block wide) inflated by the
        // radii, with the default offsets x/z 0 and y +1, so the integer
        // positions run from origin + offset - radius to origin + offset +
        // radius inclusive.
        let radius = self.radius.clamp(0, TRANSMITTER_MAX_RADIUS);
        let mut positions = Vec::new();
        for x in origin[0] - radius..=origin[0] + radius {
            for y in origin[1] + 1 - radius..=origin[1] + 1 + radius {
                for z in origin[2] - radius..=origin[2] + radius {
                    let at = [x, y, z];
                    if at != origin {
                        positions.push(at);
                    }
                }
            }
        }
        positions.sort_by_key(|at| squared_distance(origin, *at));
        positions
    }

    /// What reaches a receiver: `amount` less the per-block loss, in percent,
    /// rounded down (upstream `calculateLoss`: `amt - floor(amt * loss * d / 100)`).
    #[must_use]
    pub fn loss(amount: i32, distance: i32) -> i32 {
        let amount = amount.max(0);
        let lost =
            i64::from(amount) * i64::from(distance.max(0)) * i64::from(TRANSMITTER_LOSS_PER_BLOCK)
                / 100;
        let lost = i32::try_from(lost).unwrap_or(i32::MAX);
        (amount - lost).max(0)
    }

    /// One area push: the amount that leaves the buffer and the amount that
    /// reaches the receiver, the per-block loss destroyed on the way. `room`
    /// is the receiver's free space; the buffer pays the full amount.
    pub fn charge(&mut self, distance: i32, room: i32) -> Option<(i32, i32)> {
        let send = self
            .energy
            .clamp(0, TRANSMITTER_FE_PER_TICK)
            .min(room.max(0));
        if send == 0 {
            return None;
        }
        let receive = Self::loss(send, distance);
        self.energy -= send;
        Some((send, receive))
    }

    /// Clamp what was read back from a save into a valid state.
    pub fn normalise(&mut self) {
        self.energy = clamp_energy(self.energy, TRANSMITTER_CAPACITY);
        self.radius = self.radius.clamp(0, TRANSMITTER_MAX_RADIUS);
    }

    /// Whether the machine holds anything a fresh one does not, so a broken
    /// one's item must carry it (the inverse of upstream `isDefaultSettings`):
    /// the buffer, the redstone control, the six faces, the area radius and
    /// the filter's flags.
    #[must_use]
    pub fn carries_settings(&self) -> bool {
        *self != Self::default()
    }

    /// The seven data slots the transmitter's menu syncs: the six faces in
    /// `Direction::ALL`'s order (down, up, north, south, west, east), then the
    /// redstone mode's saved ordinal.
    ///
    /// Upstream's `BaseMachineContainer` syncs the powered machine's energy
    /// pair. The transmitter has no per-side editor upstream (its GUI edits
    /// redstone, area and filter), and this port's faces are its own settings,
    /// edited by `/justdirethings side`: the menu shows them, and the mode,
    /// instead.
    #[must_use]
    pub fn menu_data(&self) -> [i32; 7] {
        let mut data = [0; 7];
        for (slot, mode) in data.iter_mut().zip(self.sides) {
            *slot = mode.ordinal();
        }
        data[6] = self.redstone.mode.ordinal();
        data
    }
}

/// The squared distance between two positions, the area scan's sort key
/// (upstream sorts its box stream by `distSqr`).
fn squared_distance(from: [i32; 3], to: [i32; 3]) -> i64 {
    let dx = i64::from(to[0]) - i64::from(from[0]);
    let dy = i64::from(to[1]) - i64::from(from[1]);
    let dz = i64::from(to[2]) - i64::from(from[2]);
    dx * dx + dy * dy + dz * dz
}

// --- the transmitter's filter (slice 18, gap 4) ---

/// One filled filter slot as matching sees it: the item and, when the filter
/// compares components, its component patch as a stable key (upstream
/// `ItemStackKey`: the item holder and, only with `compareNBT`, the patch).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FilterEntry {
    pub item: String,
    pub components: Option<String>,
}

impl FilterEntry {
    /// Upstream `ItemStackKey.equals`: the same item, and - only when the
    /// filter compares components - the same patch.
    fn matches(&self, item: &str, components: Option<&str>, compare_nbt: bool) -> bool {
        self.item == item && (!compare_nbt || self.components.as_deref() == components)
    }
}

/// Upstream `FilterData`'s saved flags: whether the list is an allowlist
/// (false, the default, makes it a blocklist) and whether a stack's components
/// are part of its key.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct FilterSettings {
    pub allowlist: bool,
    pub compare_nbt: bool,
}

impl FilterSettings {
    /// Upstream `isStackValidFilter`: a listed stack passes exactly when the
    /// list is an allowlist, an unlisted one exactly when it is not.
    #[must_use]
    pub fn accepts(&self, entries: &[FilterEntry], item: &str, components: Option<&str>) -> bool {
        let listed = entries
            .iter()
            .any(|entry| entry.matches(item, components, self.compare_nbt));
        if listed {
            self.allowlist
        } else {
            !self.allowlist
        }
    }

    /// The info line's filter field: whether the list allows or denies, what a
    /// key compares, and the listed items.
    #[must_use]
    pub fn describe(&self, items: &[String]) -> String {
        format!(
            "{}{} [{}]",
            if self.allowlist { "allow" } else { "deny" },
            if self.compare_nbt { "nbt" } else { "item" },
            items.join(" ")
        )
    }
}

// --- the generators' push into neighbours (slice 12, gap 1) ---

/// The most FE the Simple Coal Generator offers one neighbour per tick:
/// `GENERATOR_T1_FE_PER_TICK × 10`, upstream `providePowerAdjacent`.
pub const PUSH_PER_NEIGHBOUR: i32 = 10_000;
/// The Fuel Generator's offer: `GENERATOR_FLUID_T1_FE_PER_TICK × 10`.
pub const FUEL_PUSH_PER_NEIGHBOUR: i32 = 50_000;

/// What one push tick gives each face, in `Direction::ALL` order.
///
/// Upstream `providePowerAdjacent` walks the six directions, asks each adjacent
/// FE handler how much of `fePerTick × 10` it would take
/// (`receiveEnergy(..., simulate)`), extracts that from its own buffer and
/// inserts it. The buffer drains as it goes, so a nearly empty buffer favours
/// the earlier face - the order is part of the rule, not an accident.
/// `receivers[i]` is face i's neighbour when the block there has an FE handler.
/// The amounts are upper bounds: a receiver's own per-call limit can still take
/// less, and the glue deducts only what it actually took.
#[must_use]
pub fn push_out(energy: i32, per_neighbour: i32, receivers: &[Option<Neighbour>; 6]) -> [i32; 6] {
    let mut left = energy.max(0);
    let mut moves = [0; 6];
    for (index, receiver) in receivers.iter().enumerate() {
        let Some(receiver) = receiver else { continue };
        let room = (receiver.capacity - receiver.amount).max(0);
        let gave = room.min(per_neighbour.max(0)).min(left);
        if gave > 0 {
            moves[index] = gave;
            left -= gave;
        }
    }
    moves
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fuel(burn_time: u32, speed_multiplier: f32) -> Fuel {
        Fuel {
            burn_time,
            speed_multiplier,
        }
    }

    fn one(fuel_item: Fuel) -> impl FnMut() -> Option<Fuel> {
        let mut taken = false;
        move || {
            if taken {
                None
            } else {
                taken = true;
                Some(fuel_item)
            }
        }
    }

    #[test]
    fn the_defaults_are_upstreams() {
        assert_eq!(CAPACITY, 1_000_000);
        assert_eq!(FE_PER_FUEL_TICK, 15);
        assert_eq!(BURN_SPEED_MULTIPLIER, 4);
        assert_eq!(Generator::new().fuel_multiplier, 1);
        assert_eq!(Generator::new().fe_per_tick(), 60);
    }

    #[test]
    fn a_generator_with_no_fuel_makes_nothing() {
        let mut generator = Generator::new();
        let mut empty = || None;
        assert_eq!(generator.tick(&mut || true, &mut empty), 0);
        assert_eq!(generator.energy, 0);
        assert!(!generator.burning());
    }

    #[test]
    fn one_coal_yields_twenty_four_thousand_fe_over_four_hundred_ticks() {
        // Vanilla coal: 1,600 burn ticks, speed 1.0 → burn speed 4, 60 FE/t.
        let mut generator = Generator::new();
        let mut fuel = one(fuel(1_600, 1.0));
        let mut ticks = 0;
        let mut total = 0;
        loop {
            let made = generator.tick(&mut || true, &mut fuel);
            if made == 0 {
                break;
            }
            total += made;
            ticks += 1;
        }
        assert_eq!(ticks, 400, "1,600 / 4");
        assert_eq!(total, 24_000, "1,600 fuel ticks x 15 FE");
        assert_eq!(generator.energy, 24_000);
        assert_eq!(generator.fe_remaining, 0);
    }

    #[test]
    fn primal_coal_burns_twice_as_fast_for_three_times_the_energy() {
        // coal_t1: 4,800 burn ticks, speed 2.0 → burn speed 8, 120 FE/t.
        let mut generator = Generator::new();
        let mut fuel = one(fuel(4_800, 2.0));
        let mut ticks = 0;
        let mut total = 0;
        loop {
            let made = generator.tick(&mut || true, &mut fuel);
            if made == 0 {
                break;
            }
            total += made;
            ticks += 1;
        }
        assert_eq!(ticks, 600, "4,800 / 8");
        assert_eq!(total, 72_000, "4,800 fuel ticks x 15 FE");
        assert_eq!(generator.fuel_multiplier, 2);
    }

    #[test]
    fn a_coal_block_is_nine_coals_at_its_tier_speed() {
        // Slice 3 (gap 10): burn times are the jar's furnace_fuels data map
        // (coalblock_t1 48,000 ticks), speeds are CoalBlock_T1..T4's
        // getBurnSpeedMultiplier (2/4/8/16). t1 at speed 2: 48,000 fuel ticks
        // x 15 FE = 720,000 FE over 48,000 / (4 x 2) = 6,000 ticks at 120 FE/t.
        let mut generator = Generator::new();
        let mut coal_block_fuel = one(fuel(48_000, 2.0));
        let mut ticks = 0;
        let mut total = 0;
        loop {
            let made = generator.tick(&mut || true, &mut coal_block_fuel);
            if made == 0 {
                break;
            }
            total += made;
            ticks += 1;
        }
        assert_eq!(ticks, 6_000, "48,000 / (4 x 2)");
        assert_eq!(total, 720_000, "48,000 fuel ticks x 15 FE");
        assert_eq!(generator.fuel_multiplier, 2);
        // The charcoal block (16,000 ticks, no speed class, so multiplier 1):
        // 16,000 x 15 = 240,000 FE over 4,000 ticks at 60 FE/t.
        let mut generator = Generator::new();
        let mut fuel = one(fuel(16_000, 1.0));
        let mut ticks = 0;
        let mut total = 0;
        loop {
            let made = generator.tick(&mut || true, &mut fuel);
            if made == 0 {
                break;
            }
            total += made;
            ticks += 1;
        }
        assert_eq!(ticks, 4_000, "16,000 / 4");
        assert_eq!(total, 240_000, "16,000 fuel ticks x 15 FE");
        assert_eq!(generator.fuel_multiplier, 1);
    }

    #[test]
    fn a_full_buffer_burns_no_fuel() {
        let mut generator = Generator {
            energy: CAPACITY,
            ..Generator::new()
        };
        let mut calls = 0;
        let mut counter = || {
            calls += 1;
            Some(fuel(1_600, 1.0))
        };
        assert_eq!(generator.tick(&mut || true, &mut counter), 0);
        assert_eq!(calls, 0, "the item must not even be looked at");
        assert_eq!(generator.energy, CAPACITY);
    }

    #[test]
    fn a_nearly_full_buffer_keeps_the_rest_of_the_burn() {
        let mut generator = Generator {
            energy: CAPACITY - 10,
            ..Generator::new()
        };
        let mut fuel = one(fuel(1_600, 1.0));
        assert_eq!(
            generator.tick(&mut || true, &mut fuel),
            10,
            "only the room left"
        );
        assert_eq!(generator.energy, CAPACITY);
        assert!(
            generator.burning(),
            "the rest of the fuel stays for when there is room"
        );
        let left = generator.fe_remaining;
        assert_eq!(left, 24_000 - 10);
        // Nothing more fits, so nothing more burns.
        assert_eq!(generator.tick(&mut || true, &mut fuel), 0);
        assert_eq!(generator.fe_remaining, left);
    }

    #[test]
    fn one_coal_is_conserved_when_the_buffer_fills_up_and_drains() {
        let mut generator = Generator::new();
        let mut fuel = one(fuel(1_600, 1.0));
        let mut total = 0;
        for tick in 0..1_000 {
            // Drain the buffer every 100 ticks so it never fills for good.
            if tick % 100 == 99 {
                total += generator.energy;
                generator.energy = 0;
            }
            generator.tick(&mut || true, &mut fuel);
        }
        total += generator.energy;
        assert_eq!(total, 24_000, "no energy is destroyed at the buffer's edge");
    }

    #[test]
    fn output_continues_across_a_fuel_boundary_in_one_tick() {
        // Two 100-tick fuels are 1,500 FE each; at 60 FE/t that is 50 full
        // ticks, with the boundary tick paying a whole 60 rather than half.
        let mut generator = Generator::new();
        let mut remaining = 2;
        let mut fuel = move || {
            if remaining == 0 {
                return None;
            }
            remaining -= 1;
            Some(fuel(100, 1.0))
        };
        let mut made = Vec::new();
        for _ in 0..50 {
            made.push(generator.tick(&mut || true, &mut fuel));
        }
        assert_eq!(made.iter().sum::<i32>(), 3_000, "two 100-tick fuels");
        assert!(
            made.iter().all(|made| *made == 60),
            "the fuel boundary costs no tick: {made:?}"
        );
    }

    #[test]
    fn a_disabled_generator_burns_nothing() {
        let mut generator = Generator::new();
        let mut fuel = one(fuel(1_600, 1.0));
        assert_eq!(generator.tick(&mut || false, &mut fuel), 0);
        assert_eq!(generator.energy, 0);
        assert!(!generator.burning());
    }

    #[test]
    fn something_that_does_not_burn_is_not_consumed() {
        let mut generator = Generator::new();
        let mut empty = || None;
        assert!(!generator.load_fuel(&mut empty));
        assert_eq!(generator.fe_remaining, 0);
    }

    #[test]
    fn normalise_clamps_what_a_save_holds() {
        let mut generator = Generator {
            energy: -5,
            fe_remaining: -2,
            burn_remaining: -9,
            max_burn: -1,
            fuel_multiplier: 0,
            ..Generator::new()
        };
        generator.normalise();
        assert_eq!(generator.energy, 0);
        assert_eq!(generator.fe_remaining, 0);
        assert_eq!(generator.burn_remaining, 0);
        assert_eq!(generator.max_burn, 0);
        assert_eq!(generator.fuel_multiplier, 1);

        let mut over = Generator {
            energy: CAPACITY + 100,
            ..Generator::new()
        };
        over.normalise();
        assert_eq!(over.energy, CAPACITY);
    }

    // --- the redstone control (slice 2) ---

    #[test]
    fn the_four_modes_are_upstreams_and_round_trip() {
        // Upstream's declaration order is the saved ordinal: IGNORED, LOW, HIGH, PULSE.
        let names = RedstoneMode::ALL.map(RedstoneMode::name);
        assert_eq!(names, ["ignored", "low", "high", "pulse"]);
        for (ordinal, mode) in RedstoneMode::ALL.into_iter().enumerate() {
            assert_eq!(mode.ordinal(), ordinal as i32, "{mode:?} keeps its ordinal");
            assert_eq!(
                RedstoneMode::from_ordinal(ordinal as i32),
                mode,
                "{mode:?} round-trips through the save"
            );
            assert_eq!(RedstoneMode::parse(mode.name()), Some(mode));
        }
        assert_eq!(RedstoneMode::parse("HIGH"), Some(RedstoneMode::High));
        assert_eq!(RedstoneMode::parse("silly"), None);
        // The order is load-bearing on its own: the ordinal *is* the saved value.
        assert_eq!(RedstoneMode::ALL.len(), 4);
    }

    #[test]
    fn an_unknown_saved_mode_reads_as_ignored() {
        // Upstream indexes an array and would throw; a save from a newer build
        // must not refuse to load the block.
        assert_eq!(RedstoneMode::from_ordinal(-1), RedstoneMode::Ignored);
        assert_eq!(RedstoneMode::from_ordinal(9), RedstoneMode::Ignored);
        assert_eq!(RedstoneMode::default(), RedstoneMode::Ignored);
    }

    #[test]
    fn ignored_runs_whatever_the_signal() {
        let mut control = RedstoneControl::default();
        assert!(control.active(), "IGNORED runs with no signal");
        control.sample(true);
        assert!(control.active(), "IGNORED runs with a signal");
    }

    #[test]
    fn low_runs_unpowered_high_runs_powered() {
        let mut low = RedstoneControl {
            mode: RedstoneMode::Low,
            ..RedstoneControl::default()
        };
        assert!(low.active(), "LOW runs with no signal");
        low.sample(true);
        assert!(
            !low.active(),
            "LOW must not run while a neighbour powers it"
        );
        low.sample(false);
        assert!(low.active(), "LOW runs again when the signal goes");

        let mut high = RedstoneControl {
            mode: RedstoneMode::High,
            ..RedstoneControl::default()
        };
        assert!(
            !high.active(),
            "HIGH with no signal must not run: nothing is powering it"
        );
        high.sample(true);
        assert!(high.active(), "HIGH runs while powered");
        high.sample(false);
        assert!(!high.active(), "HIGH stops when the signal goes");
    }

    #[test]
    fn pulse_runs_once_per_rising_edge_and_ignores_a_held_signal() {
        let mut control = RedstoneControl {
            mode: RedstoneMode::Pulse,
            ..RedstoneControl::default()
        };
        assert!(!control.active(), "PULSE with no edge yet does not run");
        control.sample(true);
        assert!(control.active(), "the rising edge runs the machine once");
        assert!(!control.active(), "the pulse is spent after one run");
        control.sample(true);
        assert!(
            !control.active(),
            "a signal that stays on rises once, so it runs no more"
        );
        control.sample(false);
        assert!(!control.active(), "a falling edge runs nothing");
        control.sample(true);
        assert!(control.active(), "the next rising edge runs it again");
    }

    /// A generator wired to its own redstone control, as the glue wires it: the
    /// signal is sampled once a tick and the gate is the control's answer.
    struct Rig {
        generator: Generator,
    }

    impl Rig {
        fn with(mode: RedstoneMode) -> Self {
            Self {
                generator: Generator {
                    redstone: RedstoneControl {
                        mode,
                        ..RedstoneControl::default()
                    },
                    ..Generator::new()
                },
            }
        }

        fn tick(&mut self, powered: bool, next_fuel: impl FnMut() -> Option<Fuel>) -> i32 {
            self.generator.redstone.sample(powered);
            let mut control = self.generator.redstone;
            let made = self.generator.tick(&mut || control.active(), next_fuel);
            self.generator.redstone = control;
            made
        }
    }

    /// Two fuels that record how many were taken.
    fn counted(
        fuel_item: Fuel,
    ) -> (
        impl FnMut() -> Option<Fuel>,
        std::rc::Rc<std::cell::Cell<u32>>,
    ) {
        let taken = std::rc::Rc::new(std::cell::Cell::new(0));
        let seen = std::rc::Rc::clone(&taken);
        let mut left = 2;
        let next = move || {
            if left == 0 {
                return None;
            }
            left -= 1;
            seen.set(seen.get() + 1);
            Some(fuel_item)
        };
        (next, taken)
    }

    #[test]
    fn a_pulse_starts_one_burn_that_then_runs_its_course() {
        // A stick's worth: 100 burn ticks at speed 4 → 25 ticks of 60 FE.
        let mut rig = Rig::with(RedstoneMode::Pulse);
        let (mut fuels, taken) = counted(fuel(100, 1.0));
        assert_eq!(rig.tick(true, &mut fuels), 60, "the rising edge starts it");
        assert_eq!(taken.get(), 1, "one fuel is taken");
        // The signal stays on with no further edge: the burn it started keeps
        // paying, because upstream only consults the gate to *start* a burn.
        let mut total = 60;
        for _ in 0..24 {
            total += rig.tick(true, &mut fuels);
        }
        assert_eq!(total, 1_500, "100 burn ticks x 15 FE");
        assert_eq!(rig.tick(true, &mut fuels), 0, "the burn is over");
        assert_eq!(taken.get(), 1, "no second fuel without a new edge");
    }

    #[test]
    fn no_new_burn_starts_without_the_next_edge() {
        let mut rig = Rig::with(RedstoneMode::Pulse);
        let (mut fuels, taken) = counted(fuel(100, 1.0));
        for _ in 0..20 {
            rig.tick(false, &mut fuels);
        }
        assert_eq!(taken.get(), 0, "an unpowered pulse machine burns nothing");
        assert_eq!(rig.generator.energy, 0);
        // A rising edge buys one burn; after it is spent, twenty more powered
        // ticks buy none.
        rig.tick(true, &mut fuels);
        for _ in 0..20 {
            rig.tick(true, &mut fuels);
        }
        assert_eq!(taken.get(), 1, "the held signal is not a series of pulses");
        // An edge that arrives while the first burn is still paying is spent on
        // nothing: upstream asks the gate to *start* a burn, and this tick is
        // not one. The fuel stays put.
        rig.tick(false, &mut fuels);
        for _ in 0..10 {
            rig.tick(true, &mut fuels);
        }
        assert_eq!(
            taken.get(),
            1,
            "an edge inside a burn starts no second fuel"
        );
        // Once the burn is over, the next rising edge does start one.
        for _ in 0..20 {
            rig.tick(true, &mut fuels);
        }
        assert!(!rig.generator.burning(), "the first burn has ended");
        rig.tick(false, &mut fuels);
        for _ in 0..25 {
            rig.tick(true, &mut fuels);
        }
        assert_eq!(taken.get(), 2, "the next rising edge starts the next fuel");
    }

    #[test]
    fn high_mode_keeps_an_in_progress_burn_and_starts_no_new_one_when_power_drops() {
        let mut rig = Rig::with(RedstoneMode::High);
        let (mut fuels, taken) = counted(fuel(100, 1.0));
        assert_eq!(
            rig.tick(false, &mut fuels),
            0,
            "unpowered HIGH does not start"
        );
        assert_eq!(taken.get(), 0);
        assert_eq!(rig.tick(true, &mut fuels), 60, "powered HIGH burns");
        // The power drops mid-burn: the burn finishes, no new fuel is taken.
        let mut total = 60;
        for _ in 0..40 {
            total += rig.tick(false, &mut fuels);
        }
        assert_eq!(total, 1_500, "the burn that started runs to its end");
        assert_eq!(taken.get(), 1, "the drop in power starts nothing new");
    }

    #[test]
    fn a_pulse_does_not_top_up_the_tick_a_burn_ends_in() {
        // 110 burn ticks are 1,650 FE: 27 full 60 FE ticks and a last one of 30.
        // Upstream asks `isActiveRedstone()` again for the top-up, and in PULSE
        // the latch is already spent, so the boundary tick pays only its 30.
        let mut rig = Rig::with(RedstoneMode::Pulse);
        let (mut fuels, taken) = counted(fuel(110, 1.0));
        for _ in 0..27 {
            assert_eq!(rig.tick(true, &mut fuels), 60, "a full tick");
        }
        assert_eq!(
            rig.tick(true, &mut fuels),
            30,
            "the boundary tick, no top-up"
        );
        assert_eq!(rig.generator.energy, 1_650, "the whole fuel is still paid");
        assert_eq!(taken.get(), 1, "the spare fuel was not pulled in to top up");
    }

    #[test]
    fn ignored_still_tops_up_the_tick_a_burn_ends_in() {
        // The same two fuels without a mode: the boundary tick pays a whole 60,
        // which is the behaviour the slice must not regress.
        let mut rig = Rig::with(RedstoneMode::Ignored);
        let (mut fuels, taken) = counted(fuel(110, 1.0));
        for _ in 0..27 {
            assert_eq!(rig.tick(true, &mut fuels), 60);
        }
        assert_eq!(rig.tick(true, &mut fuels), 60, "IGNORED tops the tick up");
        assert_eq!(taken.get(), 2, "the second fuel pays the rest");
    }

    #[test]
    fn a_falling_edge_is_kept_even_when_nothing_burned() {
        // The signal drops while the machine has no fuel: nothing is produced and
        // the slot does not move, but the saved `receiving` must still be written
        // back — otherwise the next rising edge is not a rising edge any more and
        // `PULSE` never burns its second fuel.
        let before = RedstoneControl {
            mode: RedstoneMode::Pulse,
            receiving: true,
            pulsed: false,
        };
        let after = RedstoneControl {
            receiving: false,
            ..before
        };
        assert!(
            persists(0, 0, 0, before, after),
            "a falling edge with no burn must still be written back"
        );
        assert!(
            !persists(0, 0, 0, before, before),
            "a tick that changed nothing is not written back"
        );
        assert!(persists(60, 1, 0, before, before), "a burn is written back");
        assert!(
            persists(0, 1, 0, before, before),
            "a fuel pulled but not yet paid is written back"
        );
        assert!(persists(0, 0, 60, before, before), "a push is written back");
    }

    // --- the Simple Fuel Generator (slice 8) ---

    #[test]
    fn the_fuel_generators_numbers_are_upstreams() {
        assert_eq!(FUEL_CAPACITY, 5_000_000, "GENERATOR_FLUID_T1_MAX_FE");
        assert_eq!(TANK_CAPACITY, 4_000, "GeneratorFluidT1BE.getMaxMB");
        // RefinedFuel.fePerMb() per tier, from Config's defaults.
        assert_eq!(fe_per_mb("justdirethings:refined_t2_fluid"), Some(450));
        assert_eq!(fe_per_mb("justdirethings:refined_t3_fluid"), Some(1_300));
        assert_eq!(fe_per_mb("justdirethings:refined_t4_fluid"), Some(4_000));
        // Only the refined fuels implement RefinedFuel: everything else is 0.
        for other in [
            "minecraft:water",
            "minecraft:lava",
            "justdirethings:unrefined_t2_fluid",
            "justdirethings:polymorphic_fluid",
        ] {
            assert_eq!(fe_per_mb(other), None, "{other} is not a refined fuel");
        }
    }

    #[test]
    fn one_mb_of_blaze_ember_pays_450_fe_and_one_tick_burns_exactly_one_mb() {
        let mut generator = FuelGenerator::new();
        generator.tank.insert("justdirethings:refined_t2_fluid", 10);
        let mut total = 0;
        let mut ticks = 0;
        while generator.tick(true) > 0 {
            total += 450;
            ticks += 1;
        }
        assert_eq!(ticks, 10, "one mB per tick");
        assert_eq!(total, 4_500, "10 mB x 450 FE");
        assert_eq!(generator.energy, 4_500);
        assert!(generator.tank.is_empty(), "the tank drained exactly");
    }

    #[test]
    fn the_tiers_pay_their_own_fe_per_mb() {
        for (fluid, worth) in [
            ("justdirethings:refined_t2_fluid", 450),
            ("justdirethings:refined_t3_fluid", 1_300),
            ("justdirethings:refined_t4_fluid", 4_000),
        ] {
            let mut generator = FuelGenerator::new();
            generator.tank.insert(fluid, 1);
            assert_eq!(generator.tick(true), worth, "{fluid}");
            assert!(generator.tank.is_empty());
            assert_eq!(generator.energy, worth);
        }
    }

    #[test]
    fn a_burn_the_buffer_cannot_pay_for_does_not_happen() {
        // Upstream asks canInsertEnergy for the *whole* fePerTick: 449 FE of
        // room cannot pay a 450 FE mB, so the mB stays in the tank.
        let mut generator = FuelGenerator {
            energy: FUEL_CAPACITY - 449,
            ..FuelGenerator::new()
        };
        generator.tank.insert("justdirethings:refined_t2_fluid", 1);
        assert_eq!(generator.tick(true), 0);
        assert_eq!(generator.tank.amount, 1, "nothing was drained");
        // One more FE of room and the same mB burns.
        generator.energy = FUEL_CAPACITY - 450;
        assert_eq!(generator.tick(true), 450);
        assert_eq!(generator.energy, FUEL_CAPACITY);
        assert!(generator.tank.is_empty());
    }

    #[test]
    fn a_full_buffer_burns_nothing() {
        let mut generator = FuelGenerator {
            energy: FUEL_CAPACITY,
            ..FuelGenerator::new()
        };
        generator
            .tank
            .insert("justdirethings:refined_t4_fluid", 100);
        assert_eq!(generator.tick(true), 0);
        assert_eq!(generator.tank.amount, 100);
        assert_eq!(generator.energy, FUEL_CAPACITY);
    }

    #[test]
    fn a_fluid_that_is_no_fuel_is_held_but_never_burnt() {
        let mut generator = FuelGenerator::new();
        generator.tank.insert("minecraft:water", 1_000);
        for _ in 0..40 {
            assert_eq!(generator.tick(true), 0);
        }
        assert_eq!(generator.energy, 0, "water made no FE");
        assert_eq!(generator.tank.amount, 1_000, "and the water is still there");
        assert_eq!(generator.tank.fluid.as_deref(), Some("minecraft:water"));
    }

    #[test]
    fn the_redstone_gate_stops_the_burn() {
        let mut generator = FuelGenerator::new();
        generator.tank.insert("justdirethings:refined_t2_fluid", 5);
        assert_eq!(
            generator.tick(false),
            0,
            "a gated-off machine burns nothing"
        );
        assert_eq!(generator.tank.amount, 5);
        assert_eq!(generator.tick(true), 450);
    }

    #[test]
    fn the_tank_takes_one_fluid_up_to_its_capacity() {
        let mut tank = Tank::new();
        assert_eq!(tank.insert("minecraft:water", 1_000), 1_000);
        assert_eq!(
            tank.insert("minecraft:lava", 500),
            0,
            "another fluid is refused"
        );
        assert_eq!(tank.insert("minecraft:water", 5_000), 3_000, "up to 4,000");
        assert_eq!(tank.amount, TANK_CAPACITY);
        assert_eq!(tank.insert("minecraft:water", 1), 0, "the tank is full");
        assert_eq!(tank.extract(2_500), 2_500);
        assert_eq!(tank.amount, 1_500);
        assert_eq!(tank.extract(9_999), 1_500, "it gives only what it holds");
        assert!(tank.is_empty());
        assert_eq!(tank.fluid, None, "an emptied tank forgets its fluid");
    }

    #[test]
    fn normalise_clamps_the_fuel_generators_save() {
        let mut generator = FuelGenerator {
            energy: FUEL_CAPACITY + 1,
            tank: Tank {
                fluid: Some("minecraft:water".to_owned()),
                amount: TANK_CAPACITY + 10,
            },
            ..FuelGenerator::new()
        };
        generator.normalise();
        assert_eq!(generator.energy, FUEL_CAPACITY);
        assert_eq!(generator.tank.amount, TANK_CAPACITY);
        // A save with an amount but no fluid, or a fluid but no amount, is empty.
        for tank in [
            Tank {
                fluid: None,
                amount: 500,
            },
            Tank {
                fluid: Some("minecraft:water".to_owned()),
                amount: 0,
            },
            Tank {
                fluid: Some("minecraft:water".to_owned()),
                amount: -5,
            },
        ] {
            let mut generator = FuelGenerator {
                tank,
                ..FuelGenerator::new()
            };
            generator.normalise();
            assert!(generator.tank.is_empty(), "{generator:?}");
            assert_eq!(generator.tank.fluid, None);
        }
    }

    // --- the fuel slot's container drain (slice 9, gap 3b) ---

    #[test]
    fn a_bucket_of_blaze_ember_empties_into_the_tank() {
        let tank = Tank::new();
        assert_eq!(
            container_drain(&tank, "justdirethings:refined_t2_fluid", 1_000),
            1_000
        );
    }

    #[test]
    fn a_container_gives_at_most_one_bucket_a_tick() {
        assert_eq!(
            container_drain(&Tank::new(), "justdirethings:refined_t2_fluid", 4_000),
            BUCKET_VOLUME
        );
    }

    #[test]
    fn the_tank_takes_only_its_room_and_only_its_fluid() {
        let mut tank = Tank::new();
        tank.insert("minecraft:water", 3_500);
        assert_eq!(
            container_drain(&tank, "minecraft:water", 1_000),
            500,
            "only the room left"
        );
        assert_eq!(
            container_drain(&tank, "justdirethings:refined_t2_fluid", 1_000),
            0,
            "another fluid than the tank holds"
        );
        let mut full = Tank::new();
        full.insert("minecraft:water", TANK_CAPACITY);
        assert_eq!(
            container_drain(&full, "minecraft:water", 1_000),
            0,
            "a full tank takes nothing"
        );
        assert_eq!(
            container_drain(&Tank::new(), "minecraft:water", 0),
            0,
            "an empty container gives nothing"
        );
    }

    // --- the Energy Transmitter (slice 11, gap 4) ---

    fn transmitter(energy: i32, sides: [SideMode; 6]) -> Transmitter {
        Transmitter {
            energy,
            sides,
            ..Transmitter::new()
        }
    }

    fn neighbour(amount: i32, capacity: i32) -> Option<Neighbour> {
        Some(Neighbour { amount, capacity })
    }

    #[test]
    fn the_transmitters_numbers_are_upstreams() {
        assert_eq!(
            TRANSMITTER_CAPACITY, 1_000_000,
            "ENERGY_TRANSMITTER_T1_MAX_RF"
        );
        assert_eq!(
            TRANSMITTER_FE_PER_TICK, 1_000,
            "ENERGY_TRANSMITTER_T1_RF_PER_TICK"
        );
        assert_eq!(Transmitter::new().sides, [SideMode::Both; 6]);
        assert_eq!(Transmitter::new().room(), TRANSMITTER_CAPACITY);
    }

    #[test]
    fn the_side_modes_round_trip_the_save() {
        assert_eq!(
            SideMode::ALL.map(SideMode::name),
            ["both", "pull", "push", "off"]
        );
        for (ordinal, mode) in SideMode::ALL.into_iter().enumerate() {
            assert_eq!(mode.ordinal(), ordinal as i32);
            assert_eq!(SideMode::from_ordinal(ordinal as i32), mode);
            assert_eq!(SideMode::parse(mode.name()), Some(mode));
        }
        assert_eq!(SideMode::parse("PULL"), Some(SideMode::Pull));
        assert_eq!(SideMode::parse("silly"), None);
        assert_eq!(SideMode::from_ordinal(99), SideMode::Both);
    }

    #[test]
    fn a_face_switched_off_moves_nothing() {
        let mut sides = [SideMode::Off; 6];
        sides[5] = SideMode::Push;
        let t = transmitter(500, sides);
        let mut neighbours = [None; 6];
        neighbours[5] = neighbour(0, 10_000);
        neighbours[4] = neighbour(10_000, 10_000);
        let moves = t.plan(&neighbours);
        assert_eq!(moves[5].push, 500, "the push face sends what it holds");
        assert_eq!(
            moves[4],
            Move::default(),
            "the off face beside energy moves nothing"
        );
    }

    #[test]
    fn a_pull_takes_only_what_the_source_holds_and_the_buffer_fits() {
        let mut sides = [SideMode::Off; 6];
        sides[0] = SideMode::Pull;
        let t = transmitter(TRANSMITTER_CAPACITY - 10, sides);
        let mut neighbours = [None; 6];
        neighbours[0] = neighbour(500, 10_000);
        assert_eq!(t.plan(&neighbours)[0].pull, 10, "only the room left");
        let t = transmitter(0, sides);
        neighbours[0] = neighbour(500, 10_000);
        assert_eq!(
            t.plan(&neighbours)[0].pull,
            500,
            "only what the source holds"
        );
        neighbours[0] = neighbour(50_000, 50_000);
        assert_eq!(
            t.plan(&neighbours)[0].pull,
            TRANSMITTER_FE_PER_TICK,
            "only the per-tick budget"
        );
    }

    #[test]
    fn a_push_moves_only_into_the_receivers_room() {
        let mut sides = [SideMode::Off; 6];
        sides[1] = SideMode::Push;
        let t = transmitter(800, sides);
        let mut neighbours = [None; 6];
        neighbours[1] = neighbour(9_990, 10_000);
        assert_eq!(t.plan(&neighbours)[1].push, 10, "only the receiver's room");
        neighbours[1] = neighbour(0, 10_000);
        assert_eq!(
            t.plan(&neighbours)[1].push,
            800,
            "only what the buffer holds"
        );
        let t = transmitter(5_000, sides);
        assert_eq!(
            t.plan(&neighbours)[1].push,
            TRANSMITTER_FE_PER_TICK,
            "only the per-tick budget"
        );
    }

    #[test]
    fn the_per_tick_budgets_are_shared_across_faces() {
        // Six pull faces beside six full sources move 1,000 FE in total, not 6,000.
        let t = transmitter(0, [SideMode::Pull; 6]);
        let neighbours = [neighbour(10_000, 10_000); 6];
        let moves = t.plan(&neighbours);
        assert_eq!(
            moves.iter().map(|m| m.pull).sum::<i32>(),
            TRANSMITTER_FE_PER_TICK
        );
        // The push budget is its own: 1,000 in and 1,000 out per tick.
        let t = transmitter(1_000, [SideMode::Both; 6]);
        let moves = t.plan(&neighbours);
        assert!(moves.iter().map(|m| m.push).sum::<i32>() <= TRANSMITTER_FE_PER_TICK);
    }

    #[test]
    fn a_plan_creates_and_destroys_no_energy() {
        let t = transmitter(700, [SideMode::Both; 6]);
        let mut neighbours = [None; 6];
        neighbours[0] = neighbour(300, 1_000);
        neighbours[1] = neighbour(0, 5_000);
        neighbours[2] = neighbour(2_000, 2_000);
        let moves = t.plan(&neighbours);
        let pulled: i32 = moves.iter().map(|m| m.pull).sum();
        let pushed: i32 = moves.iter().map(|m| m.push).sum();
        let after = t.energy + pulled - pushed;
        assert!(
            (0..=TRANSMITTER_CAPACITY).contains(&after),
            "the virtual buffer stays valid: {after}"
        );
        // Every FE a face gives up is one the buffer gets back, and never more
        // than the neighbour held or the receiver's room.
        for (index, m) in moves.iter().enumerate() {
            if let Some(n) = neighbours[index] {
                assert!(m.pull <= n.amount, "face {index} pulls {m:?} of {n:?}");
                assert!(
                    m.push <= (n.capacity - n.amount).max(0),
                    "face {index} pushes {m:?} into {n:?}"
                );
            }
        }
    }

    #[test]
    fn a_pulled_face_is_not_pushed_back_in_the_same_tick() {
        let mut sides = [SideMode::Off; 6];
        sides[0] = SideMode::Both;
        let t = transmitter(0, sides);
        let mut neighbours = [None; 6];
        neighbours[0] = neighbour(1_000, 1_000);
        let moves = t.plan(&neighbours);
        assert_eq!(moves[0].pull, 1_000, "the face pulls");
        assert_eq!(moves[0].push, 0, "and does not push it back");
    }

    #[test]
    fn an_empty_network_plans_nothing() {
        let t = transmitter(0, [SideMode::Both; 6]);
        assert_eq!(t.plan(&[None; 6]), [Move::default(); 6]);
    }

    #[test]
    fn a_full_buffer_pulls_nothing() {
        let t = transmitter(TRANSMITTER_CAPACITY, [SideMode::Pull; 6]);
        let neighbours = [neighbour(10_000, 10_000); 6];
        assert_eq!(t.plan(&neighbours), [Move::default(); 6]);
    }

    #[test]
    fn normalise_clamps_the_transmitters_save() {
        let mut t = transmitter(-5, [SideMode::Both; 6]);
        t.normalise();
        assert_eq!(t.energy, 0);
        let mut t = transmitter(TRANSMITTER_CAPACITY + 1, [SideMode::Both; 6]);
        t.normalise();
        assert_eq!(t.energy, TRANSMITTER_CAPACITY);
    }

    // --- the transmitter's menu (slice 16, gap 4) ---

    #[test]
    fn the_transmitters_menu_lays_out_the_six_faces_then_the_redstone_mode() {
        // The data slots are the six faces in Direction::ALL's order (down, up,
        // north, south, west, east) followed by RedstoneMode's saved ordinal
        // (ignored 0, low 1, high 2, pulse 3).
        let t = Transmitter {
            sides: [
                SideMode::Both,
                SideMode::Pull,
                SideMode::Push,
                SideMode::Off,
                SideMode::Pull,
                SideMode::Both,
            ],
            redstone: RedstoneControl {
                mode: RedstoneMode::High,
                ..RedstoneControl::default()
            },
            ..Transmitter::new()
        };
        assert_eq!(t.menu_data(), [0, 1, 2, 3, 1, 0, 2]);
    }

    #[test]
    fn the_transmitters_menu_data_follows_a_side_change() {
        let mut t = Transmitter::new();
        assert_eq!(t.menu_data(), [0, 0, 0, 0, 0, 0, 0], "a fresh transmitter");
        // The west face is index 4 (down, up, north, south, west, east).
        t.sides[4] = SideMode::Off;
        assert_eq!(t.menu_data()[4], 3, "the west face is slot 4");
        assert_eq!(&t.menu_data()[..4], &[0, 0, 0, 0], "no other face moved");
        assert_eq!(
            &t.menu_data()[5..],
            &[0, 0],
            "nor the east face or the mode"
        );
    }

    #[test]
    fn the_transmitters_menu_data_round_trips_the_saved_state() {
        for mode in SideMode::ALL {
            for index in 0..6 {
                let mut sides = [SideMode::Both; 6];
                sides[index] = mode;
                let data = transmitter(0, sides).menu_data();
                assert_eq!(
                    SideMode::from_ordinal(data[index]),
                    mode,
                    "face {index} as {mode:?}"
                );
            }
        }
        for mode in RedstoneMode::ALL {
            let t = Transmitter {
                redstone: RedstoneControl {
                    mode,
                    ..RedstoneControl::default()
                },
                ..Transmitter::new()
            };
            assert_eq!(RedstoneMode::from_ordinal(t.menu_data()[6]), mode);
        }
    }

    // --- the transmitter's area scan with loss (slice 17, gap 4) ---

    fn area_transmitter(radius: i32) -> Transmitter {
        let mut t = Transmitter::new();
        t.radius = radius;
        t
    }

    #[test]
    fn the_area_is_upstreams_inflated_box_sorted_by_distance() {
        // AreaAffectingData: the block's box inflated by the radii, the
        // default offset (0, 1, 0), the stream sorted by squared distance.
        let t = area_transmitter(1);
        let positions = t.area_positions([0, 0, 0]);
        assert_eq!(positions.len(), 26, "3x3x3 minus the block");
        assert!(!positions.contains(&[0, 0, 0]), "not the block itself");
        assert!(positions.contains(&[0, 2, 0]), "the y offset is +1");
        assert!(!positions.contains(&[0, -1, 0]), "nothing below it");
        let distances: Vec<i64> = positions
            .iter()
            .map(|p| p.iter().map(|v| i64::from(*v) * i64::from(*v)).sum())
            .collect();
        assert!(distances.windows(2).all(|w| w[0] <= w[1]), "sorted");
        assert_eq!(positions.first(), Some(&[-1, 0, 0]), "x,y,z tie order");
        let t = area_transmitter(TRANSMITTER_MAX_RADIUS);
        let positions = t.area_positions([10, 100, 10]);
        assert!(positions.contains(&[15, 100, 10]), "the +5 edge");
        assert!(positions.contains(&[5, 100, 10]), "the -5 edge");
        assert!(!positions.contains(&[16, 100, 10]), "nothing past 5");
    }

    #[test]
    fn the_area_radius_is_clamped_to_upstreams_five() {
        assert_eq!(Transmitter::new().radius, 0, "the default");
        let mut t = area_transmitter(-3);
        t.normalise();
        assert_eq!(t.radius, 0);
        let mut t = area_transmitter(12);
        t.normalise();
        assert_eq!(t.radius, TRANSMITTER_MAX_RADIUS);
        assert!(area_transmitter(1).carries_settings(), "a setting");
    }

    #[test]
    fn the_loss_is_one_percent_per_block_rounded_down() {
        // calculateLoss: amt - floor(amt * 1.0 % * |distManhattan|)
        assert_eq!(Transmitter::loss(1_000, 0), 1_000, "no distance");
        assert_eq!(Transmitter::loss(1_000, 2), 980);
        assert_eq!(Transmitter::loss(1_000, 4), 960);
        assert_eq!(Transmitter::loss(1_000, 5), 950);
        assert_eq!(Transmitter::loss(101, 1), 100, "1 lost");
        assert_eq!(Transmitter::loss(99, 1), 99, "0 lost");
    }

    #[test]
    fn a_charge_sends_the_full_amount_and_credits_the_lossy_one() {
        let mut t = transmitter(2_500, [SideMode::Off; 6]);
        assert_eq!(t.charge(2, 10_000), Some((1_000, 980)), "2 % lost");
        assert_eq!(t.energy, 1_500, "the buffer paid");
        assert_eq!(t.charge(4, 300), Some((300, 288)), "4 % lost");
        assert_eq!(t.energy, 1_200);
        let mut t = transmitter(500, [SideMode::Off; 6]);
        assert_eq!(t.charge(5, 10_000), Some((500, 475)));
        assert_eq!(t.energy, 0);
        assert_eq!(t.charge(5, 10_000), None, "nothing to send");
        assert_eq!(t.charge(5, 0), None, "no room");
    }

    // --- the generators' push into neighbours (slice 12, gap 1) ---

    #[test]
    fn the_push_offer_is_ten_times_the_fe_per_tick() {
        // Config.GENERATOR_T1_FE_PER_TICK (1,000) and GENERATOR_FLUID_T1_FE_PER_TICK
        // (5,000), the rate each generator offers per face.
        assert_eq!(PUSH_PER_NEIGHBOUR, 10_000, "GENERATOR_T1_FE_PER_TICK x 10");
        assert_eq!(
            FUEL_PUSH_PER_NEIGHBOUR, 50_000,
            "GENERATOR_FLUID_T1_FE_PER_TICK x 10"
        );
    }

    #[test]
    fn a_push_gives_each_receiver_at_most_the_offer() {
        let receivers = [neighbour(0, 1_000_000); 6];
        let moves = push_out(1_000_000, PUSH_PER_NEIGHBOUR, &receivers);
        assert_eq!(moves, [PUSH_PER_NEIGHBOUR; 6]);
    }

    #[test]
    fn a_push_drains_the_buffer_in_face_order() {
        // Direction::ALL is down, up, north, south, west, east: with 15,000 FE
        // the west face (index 4) takes the whole offer and the east the rest.
        let mut receivers = [None; 6];
        receivers[4] = neighbour(0, 1_000_000);
        receivers[5] = neighbour(0, 1_000_000);
        let moves = push_out(15_000, PUSH_PER_NEIGHBOUR, &receivers);
        assert_eq!(moves[4], 10_000);
        assert_eq!(moves[5], 5_000);
        assert_eq!(moves.iter().sum::<i32>(), 15_000);
    }

    #[test]
    fn a_generator_push_moves_only_into_the_receivers_room() {
        let mut receivers = [None; 6];
        receivers[0] = neighbour(9_990, 10_000);
        assert_eq!(push_out(50_000, PUSH_PER_NEIGHBOUR, &receivers)[0], 10);
        receivers[0] = neighbour(10_000, 10_000);
        assert_eq!(
            push_out(50_000, PUSH_PER_NEIGHBOUR, &receivers)[0],
            0,
            "a full receiver takes nothing"
        );
    }

    #[test]
    fn an_empty_buffer_pushes_nothing() {
        let receivers = [neighbour(0, 1_000_000); 6];
        assert_eq!(push_out(0, PUSH_PER_NEIGHBOUR, &receivers), [0; 6]);
        assert_eq!(push_out(-5, PUSH_PER_NEIGHBOUR, &receivers), [0; 6]);
    }

    #[test]
    fn a_push_creates_and_destroys_no_energy() {
        let mut receivers = [None; 6];
        receivers[0] = neighbour(300, 1_000);
        receivers[1] = neighbour(0, 5_000);
        receivers[2] = neighbour(2_000, 2_000);
        receivers[4] = neighbour(50_000, 50_000);
        let moves = push_out(12_345, PUSH_PER_NEIGHBOUR, &receivers);
        assert!(moves.iter().sum::<i32>() <= 12_345);
        for (index, moved) in moves.iter().enumerate() {
            match receivers[index] {
                Some(n) => {
                    assert!(*moved <= (n.capacity - n.amount).max(0), "face {index}");
                    assert!(*moved <= PUSH_PER_NEIGHBOUR, "face {index}");
                }
                None => assert_eq!(*moved, 0, "an empty face moves nothing"),
            }
        }
    }

    // --- what a broken machine carries (slice 13, gap 11) ---

    #[test]
    fn only_a_changed_machine_carries_its_settings() {
        // Upstream `isDefaultSettings()`: the drops are the plain block item
        // unless the machine holds something. Each saved family counts.
        assert!(!Generator::new().carries_settings());
        assert!(
            Generator {
                energy: 1,
                ..Generator::new()
            }
            .carries_settings(),
            "a buffer"
        );
        assert!(
            Generator {
                fe_remaining: 60,
                ..Generator::new()
            }
            .carries_settings(),
            "a burn in progress"
        );
        assert!(
            Generator {
                fuel_multiplier: 2,
                ..Generator::new()
            }
            .carries_settings(),
            "the fuel's speed"
        );
        assert!(
            Generator {
                redstone: RedstoneControl {
                    mode: RedstoneMode::High,
                    ..RedstoneControl::default()
                },
                ..Generator::new()
            }
            .carries_settings(),
            "the redstone mode"
        );

        assert!(!FuelGenerator::new().carries_settings());
        assert!(
            FuelGenerator {
                energy: 1,
                ..FuelGenerator::new()
            }
            .carries_settings()
        );
        let mut tanked = FuelGenerator::new();
        tanked.tank.insert("minecraft:water", 1);
        assert!(tanked.carries_settings(), "a tank with fluid");

        assert!(!Transmitter::new().carries_settings());
        assert!(
            Transmitter {
                energy: 1,
                ..Transmitter::new()
            }
            .carries_settings()
        );
        assert!(
            Transmitter {
                sides: [SideMode::Off; 6],
                ..Transmitter::new()
            }
            .carries_settings(),
            "a face setting"
        );
        assert!(
            Transmitter {
                filter: FilterSettings {
                    allowlist: true,
                    ..FilterSettings::default()
                },
                ..Transmitter::new()
            }
            .carries_settings(),
            "a filter setting"
        );
    }

    // --- the menu's data slots (slice 14, gap 2) ---

    #[test]
    fn the_energy_is_split_into_two_16_bit_data_slots() {
        // Upstream `poweredMachineData`: case 0 is `energy & 0xFFFF`, case 1
        // `energy >> 16`, because a data slot crosses as a short.
        assert_eq!(menu_data(0, 0, 0), [0, 0, 0, 0]);
        assert_eq!(menu_data(1, 0, 0), [1, 0, 0, 0]);
        assert_eq!(menu_data(0xFFFF, 0, 0), [0xFFFF, 0, 0, 0]);
        assert_eq!(menu_data(0x10000, 0, 0), [0, 1, 0, 0]);
        // 1,000,000 = 0xF4240: the low short is 0x4240, the high 0xF.
        assert_eq!(menu_data(1_000_000, 0, 0), [0x4240, 0xF, 0, 0]);
    }

    #[test]
    fn the_burn_counters_are_data_slots_two_and_three() {
        // The screen's `getBurnRemaining()` is data.get(2), `getMaxBurn()`
        // data.get(3).
        assert_eq!(menu_data(123, 456, 789), [123, 0, 456, 789]);
    }

    #[test]
    fn the_two_energy_slots_read_back_as_the_energy() {
        for energy in [0, 1, 0x1234, 0xFFFF, 0x10000, 999_999, 1_000_000] {
            assert_eq!(menu_energy(&menu_data(energy, 50, 60)), energy);
        }
        // A menu that has sent nothing yet reads zero, never a panic.
        assert_eq!(menu_energy(&[]), 0);
        assert_eq!(menu_energy(&[7]), 7);
    }

    // --- the fuel generator's menu (slice 15, gap 2) ---

    #[test]
    fn the_fuel_menu_lays_out_energy_then_the_tank() {
        // Upstream BaseMachineContainer adds `poweredMachineData` (2 slots)
        // first, then `fluidContainerData` (3): energy low/high, fluid id,
        // amount low/high. 1,000,000 = 0xF4240 and 1,000 = 0x3E8.
        let tank = Tank {
            fluid: Some("justdirethings:refined_t2_fluid".to_owned()),
            amount: 1000,
        };
        let data = fuel_menu_data(1_000_000, &tank);
        assert_eq!(data, [0x4240, 0xF, 8559, 1000, 0]);
        assert_eq!(menu_energy(&data), 1_000_000);
        assert_eq!(fuel_menu_amount(&data), 1000);
    }

    #[test]
    fn the_tank_amount_reassembles_from_its_two_slots() {
        for amount in [0, 1, 0xFFFF, 0x10000, 4000] {
            let tank = Tank {
                fluid: Some("justdirethings:refined_t2_fluid".to_owned()),
                amount,
            };
            let data = fuel_menu_data(0, &tank);
            assert_eq!(fuel_menu_amount(&data), amount, "amount {amount}");
        }
        // A menu that has sent nothing yet reads zero, never a panic.
        assert_eq!(fuel_menu_amount(&[]), 0);
    }

    #[test]
    fn the_tank_id_slot_is_stable_and_zero_when_empty() {
        assert_eq!(fluid_data_id(None), 0, "an empty tank has no fluid id");
        let t2 = fluid_data_id(Some("justdirethings:refined_t2_fluid"));
        // The pin exposes no numeric registry id; the port's is a 15-bit
        // FNV-1a of the fluid's name, pinned here so a change is visible.
        assert_eq!(t2, 8559);
        assert_eq!(
            fluid_data_id(Some("justdirethings:refined_t2_fluid")),
            t2,
            "the same fluid has the same id"
        );
        assert_ne!(
            t2,
            fluid_data_id(Some("justdirethings:refined_t3_fluid")),
            "two fluids do not share an id here"
        );
        assert_ne!(t2, 0);
    }

    // --- the transmitter's filter (slice 18, gap 4) ---

    fn entry(item: &str, components: Option<&str>) -> FilterEntry {
        FilterEntry {
            item: item.to_owned(),
            components: components.map(str::to_owned),
        }
    }

    #[test]
    fn an_empty_filter_takes_everything_outside_allowlist_mode() {
        // FilterData's defaults: allowlist false, so an empty list blocks nothing...
        let blocklist = FilterSettings::default();
        assert!(blocklist.accepts(&[], "justdirethings:energytransmitter", None));
        // ... and in allowlist mode an empty list lets nothing through.
        let allowlist = FilterSettings {
            allowlist: true,
            ..FilterSettings::default()
        };
        assert!(!allowlist.accepts(&[], "justdirethings:energytransmitter", None));
    }

    #[test]
    fn a_listed_item_is_refused_outside_allowlist_mode_and_taken_inside_it() {
        let entries = [entry("justdirethings:energytransmitter", None)];
        let blocklist = FilterSettings::default();
        assert!(
            !blocklist.accepts(&entries, "justdirethings:energytransmitter", None),
            "listed in a blocklist -> refused"
        );
        let allowlist = FilterSettings {
            allowlist: true,
            ..FilterSettings::default()
        };
        assert!(allowlist.accepts(&entries, "justdirethings:energytransmitter", None));
    }

    #[test]
    fn an_unlisted_item_is_the_other_way_round() {
        let entries = [entry("justdirethings:energytransmitter", None)];
        let blocklist = FilterSettings::default();
        assert!(blocklist.accepts(&entries, "justdirethings:coal_t1", None));
        let allowlist = FilterSettings {
            allowlist: true,
            ..FilterSettings::default()
        };
        assert!(!allowlist.accepts(&entries, "justdirethings:coal_t1", None));
    }

    #[test]
    fn comparing_components_makes_a_different_patch_unlisted() {
        // ItemStackKey: the item, and the patch only when compareNBT is set.
        let entries = [entry("minecraft:stone", Some("minecraft:custom_name=x"))];
        let by_item = FilterSettings::default();
        assert!(
            !by_item.accepts(&entries, "minecraft:stone", Some("minecraft:custom_name=y")),
            "components ignored -> the same item is listed"
        );
        let by_patch = FilterSettings {
            compare_nbt: true,
            ..FilterSettings::default()
        };
        assert!(
            by_patch.accepts(&entries, "minecraft:stone", Some("minecraft:custom_name=y")),
            "a different patch -> not listed"
        );
        assert!(
            !by_patch.accepts(&entries, "minecraft:stone", Some("minecraft:custom_name=x")),
            "the same patch -> listed"
        );
    }
}
