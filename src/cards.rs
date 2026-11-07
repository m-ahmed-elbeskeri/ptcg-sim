//! Card data: loaded from JSON, compiled into compact structs indexed by u16.
//! Card abilities are *data* (lists of `Effect`s) interpreted by the engine,
//! so cards are added by writing JSON, not code. See EFFECTS.md for the language.

use serde::{Deserialize, Deserializer};
use std::collections::HashMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Deserialize)]
pub enum EType {
    Grass,
    Fire,
    Water,
    Lightning,
    Psychic,
    Fighting,
    Darkness,
    Metal,
    Dragon,
    Colorless,
}
pub const N_TYPES: usize = 10;
pub const COLORLESS: usize = 9;
pub const ALL_TYPES: [EType; N_TYPES] = [
    EType::Grass,
    EType::Fire,
    EType::Water,
    EType::Lightning,
    EType::Psychic,
    EType::Fighting,
    EType::Darkness,
    EType::Metal,
    EType::Dragon,
    EType::Colorless,
];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
pub enum Status {
    Poisoned,
    Burned,
    Asleep,
    Paralyzed,
    Confused,
}
impl Status {
    /// the state::POISON.. bit
    #[inline]
    pub fn bit(self) -> u8 {
        match self {
            Status::Poisoned => 1,
            Status::Burned => 2,
            Status::Asleep => 4,
            Status::Paralyzed => 8,
            Status::Confused => 16,
        }
    }
}

/// Card tags (bit flags).
pub mod tag {
    pub const EX: u16 = 1;
    pub const MEGA: u16 = 2;
    pub const TERA: u16 = 4;
    pub const ACE_SPEC: u16 = 8;
    pub const RULE_BOX: u16 = 16;
    pub const ANCIENT: u16 = 32;
    pub const FUTURE: u16 = 64;
}

fn tag_bits(v: &[String]) -> Result<u16, String> {
    let mut t = 0;
    for s in v {
        t |= match s.as_str() {
            "ex" => tag::EX | tag::RULE_BOX,
            "mega" => tag::MEGA | tag::RULE_BOX,
            "tera" => tag::TERA,
            "ace_spec" => tag::ACE_SPEC,
            "rule_box" => tag::RULE_BOX,
            "ancient" => tag::ANCIENT,
            "future" => tag::FUTURE,
            _ => return Err(format!("unknown tag {s}")),
        };
    }
    Ok(t)
}

/// "Team Rocket's", "N's", "Lillie's"… as a small fixed string (Copy, no heap).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Hash)]
pub struct Owner {
    b: [u8; 15],
    n: u8,
}
impl Owner {
    pub fn new(s: &str) -> Owner {
        let mut o = Owner::default();
        for (i, &c) in s.as_bytes().iter().take(15).enumerate() {
            o.b[i] = c;
            o.n = i as u8 + 1;
        }
        o
    }
    pub fn is_some(&self) -> bool {
        self.n > 0
    }
    /// Owner prefix of a card name: "Team Rocket's Honchkrow" -> "Team Rocket".
    pub fn of_name(name: &str) -> Owner {
        match name.find("'s ") {
            Some(i) if i > 0 => Owner::new(&name[..i]),
            _ => Owner::default(),
        }
    }
}
impl<'de> Deserialize<'de> for Owner {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let s = String::deserialize(d)?;
        Ok(Owner::new(s.trim_end_matches("'s")))
    }
}

/// A card or ability name as a fixed string (Copy, used by filters).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Name32 {
    b: [u8; 32],
    n: u8,
}
impl Default for Name32 {
    fn default() -> Self {
        Name32 { b: [0; 32], n: 0 }
    }
}
impl Name32 {
    pub fn new(s: &str) -> Name32 {
        let mut o = Name32::default();
        for (i, &c) in s.as_bytes().iter().take(32).enumerate() {
            o.b[i] = c;
            o.n = i as u8 + 1;
        }
        o
    }
    pub fn as_bytes(&self) -> &[u8] {
        &self.b[..self.n as usize]
    }
    /// substring test ("Team Rocket's Mewtwo ex" contains "Mewtwo")
    #[inline]
    pub fn contains(&self, sub: &Name32) -> bool {
        let (h, n) = (self.as_bytes(), sub.as_bytes());
        if n.is_empty() {
            return true;
        }
        if n.len() > h.len() {
            return false;
        }
        // [perf] first-byte scan, then a byte loop (no memcmp call per window)
        let f = n[0];
        'outer: for i in 0..=h.len() - n.len() {
            if h[i] != f {
                continue;
            }
            for j in 1..n.len() {
                if h[i + j] != n[j] {
                    continue 'outer;
                }
            }
            return true;
        }
        false
    }
}
impl<'de> Deserialize<'de> for Name32 {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let s = String::deserialize(d)?;
        Ok(Name32::new(&s))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
pub enum FKind {
    Pokemon,
    Trainer,
    Item,
    Supporter,
    Tool,
    Stadium,
    Energy,
    BasicEnergy,
    SpecialEnergy,
    PokemonOrBasicEnergy,
    PokemonOrSupporter,
    ItemOrTool,
}

/// `"types": ["Psychic","Metal"]` stored as a bit mask over `EType`.
fn de_types<'de, D: Deserializer<'de>>(d: D) -> Result<Option<u16>, D::Error> {
    let v: Vec<EType> = Vec::deserialize(d)?;
    Ok(Some(v.iter().fold(0u16, |m, t| m | 1 << *t as u16)))
}

/// `["Asleep","Poisoned"]` stored as a mask of the state::POISON.. bits (empty list = all).
fn de_statuses<'de, D: Deserializer<'de>>(d: D) -> Result<u8, D::Error> {
    let v: Vec<Status> = Vec::deserialize(d)?;
    if v.is_empty() {
        return Ok(0x1f);
    }
    Ok(v.iter().fold(0u8, |m, s| m | s.bit()))
}

/// `["Colorless","Colorless"]` stored as counts per type (a cost).
fn de_cost<'de, D: Deserializer<'de>>(d: D) -> Result<[u8; N_TYPES], D::Error> {
    let v: Vec<EType> = Vec::deserialize(d)?;
    let mut c = [0u8; N_TYPES];
    for t in v {
        c[t as usize] += 1;
    }
    Ok(c)
}

/// `["Attacks","Abilities"]` stored as a mask of `fx::ATTACK | fx::ABILITY`.
fn de_fx<'de, D: Deserializer<'de>>(d: D) -> Result<u8, D::Error> {
    let v: Vec<String> = Vec::deserialize(d)?;
    let mut m = 0u8;
    for x in v {
        m |= match x.as_str() {
            "Attacks" => fx::ATTACK,
            "Abilities" => fx::ABILITY,
            // [R5 P5] effects of the opponent's Item / Supporter cards (F52)
            "Items" => fx::ITEM,
            "Supporters" => fx::SUPPORTER,
            o => return Err(serde::de::Error::custom(format!("from: {o} (Attacks | Abilities | Items | Supporters)"))),
        };
    }
    Ok(m)
}
fn fx_attacks() -> u8 {
    fx::ATTACK
}
fn yes() -> bool {
    true
}

/// Sources of effects a Pokémon can be protected from (F19).
pub mod fx {
    pub const ATTACK: u8 = 1;
    pub const ABILITY: u8 = 2;
    // ---- R5 P0: Trainer / attached-card sources (`Game::fx_kind`). Until P5 every gate treats a source
    // without ATTACK / ABILITY as before: never blocked.
    pub const ITEM: u8 = 4;
    pub const SUPPORTER: u8 = 8;
    pub const TOOL: u8 = 16;
    pub const STADIUM: u8 = 32;
    pub const ENERGY: u8 = 64;
    /// the Pokémon sources that effect prevention reads today
    pub const PK: u8 = ATTACK | ABILITY;
}

thread_local! {
    /// filters referenced by `FRef`, collected while one `Pool::from_json` parses (moved into `Pool.filters`)
    static FILTERS: std::cell::RefCell<Vec<CardFilter>> = const { std::cell::RefCell::new(Vec::new()) };
    /// [R5 P0] in-play filter parts referenced by `SRef` (moved into `Pool.xfilters`)
    static XFILTERS: std::cell::RefCell<Vec<XFilter>> = const { std::cell::RefCell::new(Vec::new()) };
    /// [R5 P0] `Count::Sum` operand lists referenced by `CRef` (moved into `Pool.count_lists`)
    static COUNT_LISTS: std::cell::RefCell<Vec<Vec<Count>>> = const { std::cell::RefCell::new(Vec::new()) };
    /// [R5 P0] language parts that parse but are not implemented yet, used by the card being parsed (a load
    /// error names them; each package removes its `PENDING` push when it implements the part)
    static PENDING: std::cell::RefCell<Vec<&'static str>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// A card filter stored out of line in `Pool.filters` (keeps `Effect` small and `Copy`).
/// `FRef::NONE` = no filter (matches everything).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FRef(pub u16);
impl FRef {
    pub const NONE: FRef = FRef(u16::MAX);
    #[inline]
    pub fn is_none(&self) -> bool {
        self.0 == u16::MAX
    }
}
impl Default for FRef {
    fn default() -> Self {
        FRef::NONE
    }
}
impl<'de> Deserialize<'de> for FRef {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let f = CardFilter::deserialize(d)?;
        Ok(FILTERS.with(|t| {
            let mut t = t.borrow_mut();
            t.push(f);
            FRef((t.len() - 1) as u16)
        }))
    }
}

/// CardDef.ab_flags bits
pub mod abf {
    /// the ability's effects contain KnockOutSelf (Damp)
    pub const KOS_SELF: u8 = 1;
}

/// Which cards an effect may pick. Every field is optional; all given fields must match.
/// The JSON object also takes the in-play / game-dependent fields of `XFilter` (F31); they are stored out
/// of line (`x`), so `CardFilter` stays `Copy` and small.
#[derive(Clone, Copy, Debug, PartialEq, Default, Deserialize)]
#[serde(from = "RawFilter")]
pub struct CardFilter {
    pub kind: Option<FKind>,
    pub stage: Option<u8>,
    pub evolution: Option<bool>,
    pub max_hp: Option<u16>,
    pub rule_box: Option<bool>,
    pub ex: Option<bool>,
    pub tera: Option<bool>,
    pub mega: Option<bool>,
    /// Pokémon type, or the type a basic energy provides
    pub etype: Option<EType>,
    pub not_type: Option<EType>,
    pub owner: Option<Owner>,
    /// exact card name, e.g. "Pikachu ex"
    pub name: Option<Name32>,
    /// Pokémon whose ability has this name, e.g. "Hide 'n' Sneak"
    pub ability: Option<Name32>,
    /// card name is not this
    pub not_name: Option<Name32>,
    /// card name contains this substring (e.g. "Colress")
    pub name_has: Option<Name32>,
    /// Pokémon has (true) / has no (false) Ability
    pub has_ability: Option<bool>,
    /// Pokémon's ability is not this one (a Pokémon without an Ability matches)
    pub not_ability: Option<Name32>,
    /// type is one of these (`["Psychic","Metal"]`)
    pub types: Option<u16>,
    pub future: Option<bool>,
    pub ancient: Option<bool>,
    /// Pokémon whose Ability Knocks Out its own Pokémon (Damp)
    pub ability_kos_self: Option<bool>,
    /// evolves from a Pokémon with this name
    pub evolves_from: Option<Name32>,
    /// ACE SPEC card
    pub ace_spec: Option<bool>,
    /// [R5 P0] the in-play / game-dependent part (F31), `SRef::NONE` = none; read by `Game::xmatch`
    pub x: SRef,
}

/// The JSON form of a `CardFilter`: the card fields plus every `XFilter` field (F31), strict.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawFilter {
    #[serde(default)]
    kind: Option<FKind>,
    #[serde(default)]
    stage: Option<u8>,
    #[serde(default)]
    evolution: Option<bool>,
    #[serde(default)]
    max_hp: Option<u16>,
    #[serde(default)]
    rule_box: Option<bool>,
    #[serde(default)]
    ex: Option<bool>,
    #[serde(default)]
    tera: Option<bool>,
    #[serde(default)]
    mega: Option<bool>,
    /// Pokémon type, or the type a basic energy provides
    #[serde(rename = "type", default)]
    etype: Option<EType>,
    #[serde(default)]
    not_type: Option<EType>,
    #[serde(default)]
    owner: Option<Owner>,
    /// exact card name, e.g. "Pikachu ex"
    #[serde(default)]
    name: Option<Name32>,
    /// Pokémon whose ability has this name, e.g. "Hide 'n' Sneak"
    #[serde(default)]
    ability: Option<Name32>,
    /// card name is not this
    #[serde(default)]
    not_name: Option<Name32>,
    /// card name contains this substring (e.g. "Colress")
    #[serde(default)]
    name_has: Option<Name32>,
    /// Pokémon has (true) / has no (false) Ability
    #[serde(default)]
    has_ability: Option<bool>,
    /// Pokémon's ability is not this one (a Pokémon without an Ability matches)
    #[serde(default)]
    not_ability: Option<Name32>,
    /// type is one of these (`["Psychic","Metal"]`)
    #[serde(default, deserialize_with = "de_types")]
    types: Option<u16>,
    #[serde(default)]
    future: Option<bool>,
    #[serde(default)]
    ancient: Option<bool>,
    /// Pokémon whose Ability Knocks Out its own Pokémon (Damp)
    #[serde(default)]
    ability_kos_self: Option<bool>,
    /// evolves from a Pokémon with this name
    #[serde(default)]
    evolves_from: Option<Name32>,
    /// ACE SPEC card
    #[serde(default)]
    ace_spec: Option<bool>,
    // ---- R5 P0: XFilter fields (F31), declared and parsed; evaluated by P1 in `Game::xmatch` ----
    #[serde(default)]
    damaged: Option<bool>,
    #[serde(default)]
    counters: Option<u8>,
    #[serde(default)]
    counters_ge: Option<u8>,
    #[serde(default)]
    hp_left_le: Option<u16>,
    #[serde(default)]
    hp_left_ge: Option<u16>,
    #[serde(default)]
    energy_le: Option<u8>,
    #[serde(default)]
    energy_ge: Option<u8>,
    #[serde(default)]
    has_energy: Option<EType>,
    #[serde(default)]
    has_card: FRef,
    #[serde(default, deserialize_with = "de_status_set")]
    status: Option<u8>,
    #[serde(default)]
    retreat: Option<u8>,
    #[serde(default)]
    retreat_le: Option<u8>,
    #[serde(default)]
    retreat_ge: Option<u8>,
    #[serde(default)]
    evolved_this_turn: Option<bool>,
    #[serde(default)]
    position: Option<Where>,
    #[serde(default)]
    resistance: Option<EType>,
    #[serde(default)]
    not_owner: Option<Owner>,
    #[serde(default)]
    attack: Option<Name32>,
    #[serde(default)]
    name_in_play: Option<Side>,
    #[serde(default)]
    type_attached: Option<SelfRef>,
    // new filter fields: add them here, in `XFilter` and in `From<RawFilter>`, below your package's anchor
    // ---- R5 P1 ----
    // ---- R5 P2 ----
    // ---- R5 P3 ----
    // ---- R5 P4 ----
    // ---- R5 P5 ----
    // ---- FINAL B ----
    /// [Final B] the card name is one of these (at most 4): `["Honedge", "Doublade", "Aegislash"]`
    #[serde(default, deserialize_with = "de_names")]
    names: Option<[Name32; 4]>,
}

/// [Final B] `"names": [...]` (1–4 card names; unused entries stay empty)
fn de_names<'de, D: Deserializer<'de>>(d: D) -> Result<Option<[Name32; 4]>, D::Error> {
    let v: Vec<String> = Vec::deserialize(d)?;
    if v.is_empty() || v.len() > 4 {
        return Err(serde::de::Error::custom(format!("`names` takes 1 to 4 card names, got {}", v.len())));
    }
    let mut o = [Name32::default(); 4];
    for (i, n) in v.iter().enumerate() {
        o[i] = Name32::new(n);
    }
    Ok(Some(o))
}

impl From<RawFilter> for CardFilter {
    fn from(r: RawFilter) -> CardFilter {
        let x = XFilter {
            damaged: r.damaged,
            counters: r.counters,
            counters_ge: r.counters_ge,
            hp_left_le: r.hp_left_le,
            hp_left_ge: r.hp_left_ge,
            energy_le: r.energy_le,
            energy_ge: r.energy_ge,
            has_energy: r.has_energy,
            has_card: r.has_card,
            status: r.status,
            retreat: r.retreat,
            retreat_le: r.retreat_le,
            retreat_ge: r.retreat_ge,
            evolved_this_turn: r.evolved_this_turn,
            position: r.position,
            resistance: r.resistance,
            not_owner: r.not_owner,
            attack: r.attack,
            name_in_play: r.name_in_play,
            type_attached: r.type_attached,
            // ---- R5 P1 ----
            // ---- R5 P2 ----
            // ---- R5 P3 ----
            // ---- R5 P4 ----
            // ---- R5 P5 ----
            // ---- FINAL B ----
            names: r.names,
        };
        let x = if x == XFilter::default() {
            SRef::NONE
        } else {
            XFILTERS.with(|t| {
                let mut t = t.borrow_mut();
                t.push(x);
                SRef((t.len() - 1) as u16)
            })
        };
        CardFilter { kind: r.kind, stage: r.stage, evolution: r.evolution, max_hp: r.max_hp, rule_box: r.rule_box, ex: r.ex, tera: r.tera, mega: r.mega, etype: r.etype, not_type: r.not_type, owner: r.owner, name: r.name, ability: r.ability, not_name: r.not_name, name_has: r.name_has, has_ability: r.has_ability, not_ability: r.not_ability, types: r.types, future: r.future, ancient: r.ancient, ability_kos_self: r.ability_kos_self, evolves_from: r.evolves_from, ace_spec: r.ace_spec, x }
    }
}

/// "Self" (`type_attached: "Self"`: the effect's own Pokémon)
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
pub enum SelfRef {
    #[serde(rename = "Self")]
    Me,
}

/// `["Poisoned", …]` as a mask of the state::POISON.. bits; `[]` = any Special Condition (`Some(0)`).
fn de_status_set<'de, D: Deserializer<'de>>(d: D) -> Result<Option<u8>, D::Error> {
    let v: Vec<Status> = Vec::deserialize(d)?;
    Ok(Some(v.iter().fold(0u8, |m, s| m | s.bit())))
}

/// A reference to an out-of-line `XFilter` in `Pool.xfilters` (F31). `SRef::NONE` = no in-play part.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SRef(pub u16);
impl SRef {
    pub const NONE: SRef = SRef(u16::MAX);
    #[inline]
    pub fn is_none(&self) -> bool {
        self.0 == u16::MAX
    }
}
impl Default for SRef {
    fn default() -> Self {
        SRef::NONE
    }
}

/// The in-play / game-dependent part of a filter (F31), stored in `Pool.xfilters`. In-play fields need a
/// slot (`Game::pmatch`); matched against a zone card (`Game::cmatch`) they fail. Evaluated by
/// `Game::xmatch` (P1). Field meanings: FEATURES_R5.md F31 (`energy_le` / `energy_ge` count Energy
/// **units provided**, PRIORITY_PLAN spec correction; `status: Some(0)` = any Special Condition;
/// `type_attached` reads `Game.fx_self`).
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct XFilter {
    pub damaged: Option<bool>,
    pub counters: Option<u8>,
    pub counters_ge: Option<u8>,
    pub hp_left_le: Option<u16>,
    pub hp_left_ge: Option<u16>,
    pub energy_le: Option<u8>,
    pub energy_ge: Option<u8>,
    pub has_energy: Option<EType>,
    pub has_card: FRef,
    pub status: Option<u8>,
    pub retreat: Option<u8>,
    pub retreat_le: Option<u8>,
    pub retreat_ge: Option<u8>,
    pub evolved_this_turn: Option<bool>,
    pub position: Option<Where>,
    pub resistance: Option<EType>,
    pub not_owner: Option<Owner>,
    pub attack: Option<Name32>,
    pub name_in_play: Option<Side>,
    pub type_attached: Option<SelfRef>,
    // ---- R5 P1 ----
    // ---- R5 P2 ----
    // ---- R5 P3 ----
    // ---- R5 P4 ----
    // ---- R5 P5 ----
    // ---- FINAL B ----
    /// the card name is one of these (empty entries unused)
    pub names: Option<[Name32; 4]>,
}

impl CardFilter {
    pub fn matches(&self, d: &CardDef) -> bool {
        if let Some(k) = self.kind {
            let ok = match k {
                FKind::Pokemon => d.is_pokemon(),
                FKind::Trainer => d.is_trainer(),
                FKind::Item => d.kind == Kind::Item,
                FKind::Supporter => d.kind == Kind::Supporter,
                FKind::Tool => d.kind == Kind::Tool,
                FKind::Stadium => d.kind == Kind::Stadium,
                FKind::Energy => d.kind == Kind::Energy,
                FKind::BasicEnergy => d.basic_energy,
                FKind::SpecialEnergy => d.kind == Kind::Energy && !d.basic_energy,
                FKind::PokemonOrBasicEnergy => d.is_pokemon() || d.basic_energy,
                FKind::PokemonOrSupporter => d.is_pokemon() || d.kind == Kind::Supporter,
                FKind::ItemOrTool => matches!(d.kind, Kind::Item | Kind::Tool),
            };
            if !ok {
                return false;
            }
        }
        if let Some(s) = self.stage {
            if !(d.is_pokemon() && d.stage == s) {
                return false;
            }
        }
        if let Some(e) = self.evolution {
            if !(d.is_pokemon() && (d.stage > 0) == e) {
                return false;
            }
        }
        if let Some(m) = self.max_hp {
            if !(d.is_pokemon() && d.hp <= m) {
                return false;
            }
        }
        let flag = |want: Option<bool>, bit: u16| want.map_or(true, |w| (d.tags & bit != 0) == w);
        if !(flag(self.rule_box, tag::RULE_BOX)
            && flag(self.ex, tag::EX)
            && flag(self.tera, tag::TERA)
            && flag(self.mega, tag::MEGA)
            && flag(self.future, tag::FUTURE)
            && flag(self.ancient, tag::ANCIENT)
            && flag(self.ace_spec, tag::ACE_SPEC))
        {
            return false;
        }
        let has_type = |t: EType| if d.is_pokemon() { d.ptype == t } else { d.kind == Kind::Energy && d.provides[t as usize] > 0 };
        if let Some(t) = self.etype {
            if !has_type(t) {
                return false;
            }
        }
        if let Some(t) = self.not_type {
            if has_type(t) {
                return false;
            }
        }
        if let Some(o) = self.owner {
            if d.owner != o {
                return false;
            }
        }
        if let Some(n) = self.name {
            if d.name32 != n {
                return false;
            }
        }
        if let Some(n) = self.ability {
            if d.ability32 != Some(n) {
                return false;
            }
        }
        if let Some(m) = self.types {
            let ok = (0..N_TYPES).any(|t| m & (1 << t) != 0 && has_type(ALL_TYPES[t]));
            if !ok {
                return false;
            }
        }
        if let Some(n) = self.not_name {
            if d.name32 == n {
                return false;
            }
        }
        if let Some(n) = self.name_has {
            if !d.name32.contains(&n) {
                return false;
            }
        }
        if let Some(h) = self.has_ability {
            if !(d.is_pokemon() && d.ability.is_some() == h) {
                return false;
            }
        }
        if let Some(n) = self.not_ability {
            if d.ability32 == Some(n) {
                return false;
            }
        }
        if let Some(k) = self.ability_kos_self {
            if (d.ab_flags & abf::KOS_SELF != 0) != k {
                return false;
            }
        }
        if let Some(n) = self.evolves_from {
            if !(d.is_pokemon() && d.stage > 0 && d.from32 == n) {
                return false;
            }
        }
        true
    }
}

/// Conditions for `Require` (card can only be played if true) and `SkipUnless`.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(tag = "c", deny_unknown_fields)]
pub enum Cond {
    MyPrizesEq { n: u8 },
    MyPrizesLe { n: u8 },
    OppPrizesEq { n: u8 },
    OppPrizesLe { n: u8 },
    MorePrizesThanOpp,
    /// any of my Pokémon were Knocked Out during the opponent's last turn
    /// (`by_attack`: by damage from an attack from the opponent's Pokémon)
    KoLastTurn {
        #[serde(default)]
        by_attack: bool,
    },
    /// this is the last card in my hand (checked when playing it)
    LastCardInHand,
    /// the effect's target Pokémon is of this type (on-attach energy triggers)
    TargetIsType { etype: EType },
    /// I have a Tera Pokémon in play
    HaveTera,
    /// opponent has at least n Benched Pokémon
    OppBenchGe { n: u8 },
    /// my Active Pokémon has at least n energy attached
    ActiveEnergyGe { n: u8 },
    /// the ability's Pokémon is in the Active Spot
    SelfActive,
    /// the ability's / attacking Pokémon has damage on it
    SelfDamaged,
    SelfCountersGe { n: u8 },
    /// a Pokémon of mine matching `filter` was Knocked Out during the opponent's last turn
    KoLastTurnMatch {
        filter: CardFilter,
        #[serde(default)]
        by_attack: bool,
    },
    /// result of the last `Flip`
    Heads,
    Tails,
    /// the ability's / attacking Pokémon has at least n energy units
    SelfEnergyGe { n: u8 },
    SelfHasSpecialEnergy,
    StadiumInPlay,
    OppActiveEx,
    OppActiveTera,
    OppActiveStage { n: u8 },
    OppActiveEvolution,
    OppActiveType { etype: EType },
    OppActiveHasAbility,
    OppActiveDamaged,
    OppPrizesGe { n: u8 },
    /// I have at least n cards matching `filter` in hand / discard / in play
    HandHas { n: u8, filter: CardFilter },
    DiscardHas { n: u8, filter: CardFilter },
    InPlayHas { n: u8, filter: CardFilter },
    /// the ability's Pokémon has energy of this type attached
    SelfHasEnergy { etype: EType },
    // ---- round-1 feature pack (F03) ----
    /// my deck has at least n cards
    MyDeckGe { n: u8 },
    /// my Active Pokémon matches
    ActiveMatch { filter: CardFilter },
    /// at least n of my Benched Pokémon match
    BenchHas { n: u8, filter: CardFilter },
    /// every Pokémon I have in play matches
    AllInPlay { filter: CardFilter },
    /// it is my first turn of the game
    MyFirstTurn,
    /// I went first
    WentFirst,
    /// the opponent's Active has exactly n damage counters
    OppActiveCountersEq { n: u8 },
    /// at least n cards matching in the opponent's discard pile
    OppDiscardHas { n: u8, filter: CardFilter },
    /// I played a Supporter matching `filter` from my hand this turn
    PlayedSupporter { filter: CardFilter },
    /// this Pokémon moved from my Bench to the Active Spot this turn
    SelfMovedUp,
    /// this Pokémon was healed this turn
    SelfHealed,
    /// some Pokémon of mine in play shares a type with some Pokémon of the opponent's in play
    SharedTypeInPlay,
    /// another Pokémon of mine matching `filter` used an attack during my last turn
    AllyAttackedLastTurn { filter: CardFilter },
    /// this Pokémon used the attack named `name` during my last turn
    UsedAttackLastTurn { name: Name32 },
    /// one of my Pokémon used the attack named `name` during my last turn (Angelite)
    AnyUsedAttackLastTurn { name: Name32 },
    /// an energy or tool attached to this Pokémon matches
    SelfHasCard { filter: CardFilter },
    /// this Pokémon is my Active and has a Special Condition
    SelfHasStatus,
    /// the Stadium in play matches
    StadiumIs { filter: CardFilter },
    /// the X register (cards counted / moved by the last counting choice) is at least n
    XGe { n: u8 },
    /// the Sel register contains my Active Pokémon
    SelHasActive,
    // ---- round 2 ----
    /// my Bench has room for another Pokémon
    BenchSpace,
    // ---- round 4 ----
    /// the effect's own Pokémon has at most n HP left
    SelfHpLeftLe { n: u16 },
    // ---- round 4 merge ----
    /// a Stadium is in play and I played it ("if you have a Stadium in play")
    StadiumMine,
    /// a Pokémon Tool is attached to any Pokémon in play (either player's; Tool Scrapper)
    ToolInPlay,
    // ---- R5 P0: declared; evaluated by `Game::cond` (P1) ----
    /// `a op b` (F32)
    Cmp {
        #[serde(deserialize_with = "de_count")]
        a: Count,
        op: CmpOp,
        #[serde(deserialize_with = "de_count")]
        b: Count,
    },
    /// the effect's own Pokémon (`Game.fx_self`) matches (F31)
    SelfMatch { filter: CardFilter },
    /// the opponent's Active Pokémon matches (F31)
    OppActiveMatch { filter: CardFilter },
    // ---- R5 P1 ----
    // ---- R5 P2 ----
    /// attack pass 1 (F37): a hit of this attack Knocked Out its target (damage >= HP)
    KoByThisAttack,
    /// on-damaged (F37): the holder's Weakness is the Attacking Pokémon's type
    WeakToAttacker,
    // ---- R5 P3 ----
    // ---- R5 P4 ----
    // ---- R5 P5 ----
}

/// `Cond::Cmp` operator.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
pub enum CmpOp {
    Eq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
}
impl CmpOp {
    #[inline]
    pub fn test(self, a: i32, b: i32) -> bool {
        match self {
            CmpOp::Eq => a == b,
            CmpOp::Ne => a != b,
            CmpOp::Lt => a < b,
            CmpOp::Le => a <= b,
            CmpOp::Gt => a > b,
            CmpOp::Ge => a >= b,
        }
    }
}

/// Whose cards a `Count` reads.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Deserialize)]
pub enum CSide {
    #[default]
    Me,
    Opp,
    Both,
}

/// Which Pokémon a `Count` reads: `Self` = the effect's own Pokémon (attacker / ability holder / Trainer target).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Deserialize)]
pub enum CWhere {
    #[default]
    #[serde(rename = "Self")]
    Me,
    Active,
    Bench,
    All,
    /// the Pokémon in the Sel register
    Sel,
    Any,
}
fn cwhere_any() -> CWhere {
    CWhere::Any
}

/// A reference to an out-of-line operand list of `Count::Sum` in `Pool.count_lists`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CRef(pub u16);
impl<'de> Deserialize<'de> for CRef {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let v: Vec<serde_json::Value> = Vec::deserialize(d)?;
        let mut list = Vec::with_capacity(v.len());
        for x in v {
            list.push(count_from_value(x).map_err(serde::de::Error::custom)?);
        }
        Ok(COUNT_LISTS.with(|t| {
            let mut t = t.borrow_mut();
            t.push(list);
            CRef((t.len() - 1) as u16)
        }))
    }
}

/// A number read from the game state (F32). JSON: an object tagged `k`, or a bare number (= `Const`).
/// `Game::count` evaluates it; P0 implements `Const` and `X`, P1 the rest (a card using another kind is
/// a load error until then).
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(tag = "k", deny_unknown_fields)]
pub enum Count {
    Const { n: i16 },
    /// the X register
    X,
    /// cards in that hand (matching); `reveal`: the hand is revealed (F49)
    Hand {
        #[serde(default)]
        side: CSide,
        #[serde(default)]
        filter: FRef,
        #[serde(default)]
        reveal: bool,
    },
    Deck {
        #[serde(default)]
        side: CSide,
    },
    Prizes {
        #[serde(default)]
        side: CSide,
    },
    /// initial Prizes - remaining
    PrizesTaken {
        #[serde(default)]
        side: CSide,
    },
    /// Prizes that player took during the last turn (Player `prize_mark`, P1)
    PrizesTakenLastTurn {
        #[serde(default)]
        side: CSide,
    },
    Discard {
        #[serde(default)]
        side: CSide,
        #[serde(default)]
        filter: FRef,
    },
    Bench {
        #[serde(default)]
        side: CSide,
    },
    /// Pokémon in play (the filter may use F31 fields)
    InPlay {
        #[serde(default)]
        side: CSide,
        #[serde(rename = "where", default = "cwhere_any")]
        wh: CWhere,
        #[serde(default)]
        filter: FRef,
        #[serde(default)]
        except_self: bool,
    },
    /// attached Energy cards matching `card` on Pokémon matching `pokemon`
    EnergyCards {
        #[serde(default)]
        side: CSide,
        #[serde(rename = "where", default)]
        wh: CWhere,
        #[serde(default)]
        pokemon: FRef,
        #[serde(default)]
        card: FRef,
    },
    /// Energy units provided (`etype` incl. any-type units; Colorless / absent = all)
    EnergyUnits {
        #[serde(default)]
        side: CSide,
        #[serde(rename = "where", default)]
        wh: CWhere,
        #[serde(default)]
        pokemon: FRef,
        #[serde(default)]
        etype: Option<EType>,
    },
    /// distinct types among the attached (Basic) Energy
    EnergyTypes {
        #[serde(default)]
        side: CSide,
        #[serde(rename = "where", default)]
        wh: CWhere,
        #[serde(default)]
        basic_only: bool,
    },
    Tools {
        #[serde(default)]
        side: CSide,
        #[serde(rename = "where", default)]
        wh: CWhere,
    },
    /// Special Conditions affecting it (0-3)
    Statuses {
        #[serde(default)]
        side: CSide,
        #[serde(rename = "where", default)]
        wh: CWhere,
    },
    /// current Retreat Cost
    Retreat {
        #[serde(default)]
        side: CSide,
        #[serde(rename = "where", default)]
        wh: CWhere,
    },
    HpLeft {
        #[serde(default)]
        side: CSide,
        #[serde(rename = "where", default)]
        wh: CWhere,
    },
    Counters {
        #[serde(default)]
        side: CSide,
        #[serde(rename = "where", default)]
        wh: CWhere,
    },
    /// damage done to the effect's own Pokémon by attacks during the opponent's last turn (P2 Slot `dm_taken`)
    DamageTakenLastTurn,
    /// the sum of the listed counts (out of line)
    Sum { of: CRef },
    // ---- R5 P1 ----
    // ---- R5 P2 ----
    // ---- R5 P3 ----
    // ---- R5 P4 ----
    // ---- R5 P5 ----
}

impl Count {
    /// Reads the X register (a `Cmp` on it is evaluated where it stands, like `XGe`).
    pub fn reads_x(&self) -> bool {
        matches!(self, Count::X)
    }
}

impl Default for Count {
    fn default() -> Self {
        Count::Const { n: 0 }
    }
}

fn count_from_value(v: serde_json::Value) -> Result<Count, String> {
    if let Some(n) = v.as_i64() {
        return i16::try_from(n).map(|n| Count::Const { n }).map_err(|_| format!("count {n} out of range"));
    }
    let c = Count::deserialize(v).map_err(|e| e.to_string())?;
    // [R5 P1] `Game::count` evaluates every kind (P2 added the damage memory; the loader guard for
    // `DamageTakenLastTurn` was removed in the R5 final pass: Mega Heracross ex Juggernaut Horn)
    Ok(c)
}

/// A `Count` field: a bare number or a tagged object.
pub fn de_count<'de, D: Deserializer<'de>>(d: D) -> Result<Count, D::Error> {
    count_from_value(serde_json::Value::deserialize(d)?).map_err(serde::de::Error::custom)
}

/// An optional `Count` field.
pub fn de_count_opt<'de, D: Deserializer<'de>>(d: D) -> Result<Option<Count>, D::Error> {
    let v = serde_json::Value::deserialize(d)?;
    if v.is_null() {
        return Ok(None);
    }
    count_from_value(v).map(Some).map_err(serde::de::Error::custom)
}

impl Cond {
    /// Conditions that read the registers set by earlier effects of the same list:
    /// inside attacks they are evaluated where they stand, after preceding side effects.
    pub fn reads_registers(&self) -> bool {
        matches!(self, Cond::XGe { .. } | Cond::SelHasActive) || matches!(self, Cond::Cmp { a, b, .. } if a.reads_x() || b.reads_x())
            // [R5 P2] read after the damage (pass 1)
            || matches!(self, Cond::KoByThisAttack)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Deserialize)]
pub enum Src {
    #[default]
    Deck,
    Discard,
    /// top `look` cards of the deck
    Top,
    /// bottom `look` cards of the deck
    Bottom,
    /// the choosing player's hand
    Hand,
    /// the choosing player's opponent's hand (revealed)
    OppHand,
    /// [R5 P4] the opponent's top `look` cards / deck / discard pile (F46): the zone owner's Bench / Pokémon
    /// receive what is put into play; the effect's player chooses
    OppTop,
    OppDeck,
    OppDiscard,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Deserialize)]
pub enum Dst {
    #[default]
    Hand,
    Bench,
    /// shuffle into deck
    Deck,
    /// the discard pile (of the zone's owner)
    Discard,
    /// on top of the deck after the search's shuffle, in pick order (first pick on top)
    Top,
    /// on the bottom of the deck, in pick order
    Bottom,
    /// attach to one of my Pokémon chosen after each pick (the effect's recipient rules `to` apply)
    #[serde(alias = "Attach")]
    AttachChosen,
    /// attach to the first Pokémon in the Sel register
    AttachSel,
    /// attach to the effect's own Pokémon / target (internal: AttachFromHand)
    AttachSelf,
    /// evolve the effect's target (internal: Rare Candy)
    Evolve,
    /// the picked card replaces the target Pokémon's card (everything attached stays); the
    /// replaced card goes to the zone the pick came from (Transformation Tome, Ditto)
    Swap,
    // ---- FINAL B ----
    /// [Final B] `from: Hand` only: "reveal any number of … from your hand": each pick is shown to the opponent
    /// and stays in the hand (held aside until the search ends, so it isn't offered again); X = cards revealed
    Reveal,
}

/// What happens to the looked-at cards a `from: Top` search did not take.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Deserialize)]
pub enum Rest {
    #[default]
    Shuffle,
    Bottom,
    Discard,
    /// shuffled, then put on the bottom (the owner doesn't know their order)
    ShuffleBottom,
    /// [R5 P4] the cards not taken stay where they are, in order (F49 `Rest::Keep`); the chooser knows them
    Keep,
}

/// A Pokémon position relative to the effect's player and its own Pokémon ("Self").
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Deserialize)]
pub enum ESlot {
    /// the effect's own Pokémon (ability / attacker / the Trainer's target); also "Target"
    #[default]
    #[serde(rename = "Self", alias = "Target")]
    Itself,
    OwnAny,
    OwnBench,
    /// my Pokémon other than the effect's own (MoveEnergy `from`) / other than the source (`to`)
    OwnOther,
    OwnActive,
    /// the first Pokémon in the Sel register
    Sel,
    OppAny,
    OppActive,
    OppBench,
    /// the opponent's Pokémon other than the source (MoveEnergy `to`)
    OppOther,
    /// [R5 P5] every Pokémon of mine the last `HealAll` healed (F45; all of them: Sel holds only 4)
    SelAll,
    // ---- FINAL A ----
    /// [Final A] the Attacking Pokémon (an `OnDamaged` trigger; found by uid, also after it left the Active
    /// Spot during its attack: Turtonator Shell Spikes). It belongs to the opponent of the effect's player.
    Attacker,
}
impl ESlot {
    #[inline]
    pub fn opp(self) -> bool {
        matches!(self, ESlot::OppAny | ESlot::OppActive | ESlot::OppBench | ESlot::OppOther | ESlot::Attacker)
    }
}

/// Where moved / discarded cards go.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Deserialize)]
pub enum EDest {
    #[default]
    Discard,
    /// shuffled into the deck
    Deck,
    Hand,
}

/// Recipient rules of an attach: which of my Pokémon may receive the card.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AttachTo {
    #[serde(default)]
    pub filter: FRef,
    #[serde(rename = "where", default)]
    pub wh: ToWhere,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Deserialize)]
pub enum ToWhere {
    #[default]
    Any,
    Bench,
    Active,
    /// the effect's own Pokémon: no choice
    #[serde(rename = "Self")]
    Itself,
}

/// `Heal` / `PlaceOwnCounters` target.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Deserialize)]
pub enum EffTarget {
    /// the effect's own Pokémon / the Trainer's target
    #[default]
    Target,
    /// the first Pokémon in the Sel register
    Sel,
    /// 1 of my Pokémon picked by the player
    Choose,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Deserialize)]
pub enum Sides {
    Own,
    Opp,
    #[default]
    Both,
}

/// `PassiveAbilityLock` scope
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Deserialize)]
pub enum LockWhere {
    Active,
    #[default]
    All,
    /// [R5 P5] only Benched Pokémon (F52 Sticky Bind)
    Bench,
}

/// The effect vocabulary (see EFFECTS.md).
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(tag = "op", deny_unknown_fields)]
pub enum Effect {
    // ---- attack damage modifiers (attack only) ----
    CoinDamage { flips: u8, per: u16 },
    CoinOrFail,
    /// per energy attached to the attacker (`etype`: only units of that type, incl. any-type units)
    PerEnergy {
        per: u16,
        #[serde(default)]
        etype: Option<EType>,
    },
    PerOppEnergy { per: u16 },
    PerBench { per: u16 },
    BonusIfDamaged { amount: u16 },
    // ---- attack side effects (attack only) ----
    /// `counters` [R5 P2, F38]: a Poisoning that places this many counters each Checkup (0 = the normal 1)
    Status {
        status: Status,
        #[serde(default)]
        counters: u8,
    },
    CoinStatus {
        status: Status,
        #[serde(default)]
        counters: u8,
    },
    SelfDamage { amount: u16 },
    /// damage to 1 of the opponent's Benched Pokémon (matching `filter`), the attacker's choice
    Snipe {
        amount: u16,
        #[serde(default)]
        filter: FRef,
        /// [R5 P2, F34] Opp (default) | Own: 1 of my Benched Pokémon
        #[serde(default = "sides_opp")]
        side: Sides,
    },
    /// damage to each of the opponent's Benched Pokémon (`both`: also mine)
    SpreadBench {
        amount: u16,
        #[serde(default)]
        both: bool,
        /// [R5 P2, F34] Opp (default) | Own | Both (`both: true` = Both)
        #[serde(default = "sides_opp")]
        side: Sides,
    },
    /// [R5 P2, F37] `from_damage`: heal the damage this attack did to the opponent's Active
    HealSelf {
        #[serde(default)]
        amount: u16,
        #[serde(default)]
        from_damage: bool,
    },
    DiscardSelfEnergy { n: u8 },
    DiscardOppEnergy { n: u8 },
    CantAttackNext,
    // ---- general ----
    AccelFromDeck { etype: EType, n: u8 },
    AccelFromDiscard {
        etype: EType,
        n: u8,
        #[serde(default)]
        bench_only: bool,
        #[serde(default)]
        recipient: Option<EType>,
    },
    Draw { n: u8 },
    DrawUntil { n: u8 },
    DiscardHandDraw { n: u8 },
    ShuffleHandDraw { n: u8 },
    OppShuffleHandDraw { n: u8 },
    BothShuffleDraw { me: u8, opp: u8 },
    /// opponent puts their hand on the bottom of their deck, then draws n if they did
    OppHandBottomDraw { n: u8 },
    /// opponent discards (random) cards until they have n
    OppDiscardTo { n: u8 },
    /// pick up to `n` cards matching `filter` from `from` and put them in `dest`
    Search {
        n: u8,
        #[serde(default)]
        filter: CardFilter,
        #[serde(default)]
        from: Src,
        #[serde(default)]
        look: u8,
        #[serde(default)]
        dest: Dst,
        /// a card also qualifies if it matches `alt` (F11)
        #[serde(default)]
        alt: FRef,
        /// per-pool caps (default n)
        #[serde(default)]
        n_main: Option<u8>,
        #[serde(default)]
        n_alt: Option<u8>,
        /// after the first pick only cards of the same pool (filter / alt) qualify
        #[serde(default)]
        exclusive: bool,
        /// no two picks of this search share a type
        #[serde(default)]
        distinct_types: bool,
        /// the type differs from every card picked earlier by this card / ability / attack
        #[serde(default)]
        distinct_from_prev: bool,
        /// must pick at least min (if possible)
        #[serde(default)]
        min: u8,
        /// from Top: what happens to the looked-at cards not taken
        #[serde(default)]
        rest: Rest,
        /// dest Attach: recipient rules
        #[serde(default)]
        to: AttachTo,
        /// the picked cards are shown to the opponent (default: when `filter` / `alt` restrict the search)
        #[serde(default)]
        reveal: Option<bool>,
        /// [R5 P4] up to X cards (n = X)
        #[serde(default)]
        per_x: bool,
        /// [Final B] `dest: Bench`: Evolution Pokémon matching `filter` may be put onto the Bench too
        /// (Familial March: "put them onto your Bench")
        #[serde(default)]
        any_stage: bool,
    },
    // legacy shorthands (still used by the test pool)
    SearchBasic { n: u8 },
    SearchBasicToBench { n: u8 },
    SearchPokemon { n: u8 },
    SearchEvolution { n: u8 },
    SearchEnergy { n: u8 },
    RecoverEnergy { n: u8 },
    RecoverPokemon { n: u8 },
    // ---- targeted (the trainer's target parameter) ----
    Gust,
    /// gust, then switch my Active with my best Benched Pokémon (Prime Catcher)
    GustAndSwitch,
    /// flip a coin; heads: gust (Pokémon Catcher)
    CoinGust,
    Switch,
    Heal {
        #[serde(default)]
        amount: u16,
        #[serde(default)]
        target: EffTarget,
        /// [R5 P5] heal all damage (F45)
        #[serde(default)]
        full: bool,
        /// [R5 P5] `target: Choose`: which of my Pokémon may be picked (position, filter)
        #[serde(rename = "where", default)]
        wh: Where,
        #[serde(default)]
        filter: FRef,
    },
    /// discard an energy from the target opponent Pokémon
    OppEnergyDiscard {
        #[serde(default)]
        coin: bool,
        #[serde(default)]
        special_only: bool,
    },
    /// move a basic energy from another of my Pokémon to the target (Energy Switch)
    MoveBasicEnergy,
    /// evolve the target Basic straight to a Stage 2 from hand (Rare Candy)
    RareCandy,
    // ---- this-turn bonuses ----
    TurnBonus {
        amount: u16,
        #[serde(default)]
        vs_ex: bool,
        #[serde(default)]
        etype: Option<EType>,
        #[serde(default)]
        no_rule_box: bool,
    },
    // ---- control flow ----
    Require { cond: Cond },
    SkipUnless { cond: Cond, n: u8 },
    // ---- triggers ----
    /// put damage on the attacking Pokémon (on_damaged triggers)
    /// [R5 P2, F37] `per_x`: amount × X
    DamageAttacker {
        amount: u16,
        #[serde(default)]
        per_x: bool,
    },
    /// switch the target Benched Pokémon into the Active Spot (Jet Energy)
    PromoteTarget,
    // ---- tools (attached passives) ----
    ToolHp { amount: u16 },
    ToolDamage {
        amount: u16,
        #[serde(default)]
        vs_ex: bool,
        #[serde(default)]
        no_rule_box: bool,
        /// only if the holder matches (e.g. {"name":"Pikachu ex"})
        #[serde(default)]
        holder: Option<CardFilter>,
        #[serde(default)]
        if_poisoned: bool,
    },
    /// tool / energy (F41): the holder's Retreat Cost is `n` less; [R5 P3] `set`: it is `set` (applied last,
    /// "has no Retreat Cost"); `cond`: only while it holds (self = the holder) (F44)
    ToolRetreat {
        #[serde(default)]
        n: u8,
        #[serde(default)]
        set: Option<u8>,
        #[serde(default)]
        cond: Option<Cond>,
    },
    // ---- stadium passives ----
    StadiumHp { amount: i16, filter: CardFilter },
    NoTools,
    NoAbilities { filter: CardFilter },
    /// Pokémon put onto the Bench from hand during their owner's turn get damage (Risky Ruins)
    BenchPenalty { amount: u16, filter: CardFilter },
    // ---- damage counters (not affected by Weakness/Resistance) ----
    /// put n counters on the best opponent target (KO first); where: Any | Active | Bench
    /// [R5 P2, F35] `targets`: that many different Pokémon get n counters each; `per_x`: n × X counters
    PlaceCounters {
        n: u8,
        #[serde(default)]
        r#where: Where,
        #[serde(default = "one")]
        targets: u8,
        #[serde(default)]
        per_x: bool,
    },
    /// spread n counters over the opponent's Bench to KO as much as possible
    DistributeCounters { n: u8, #[serde(default)] r#where: Where },
    /// move up to n counters from my most damaged Pokémon to the best opponent target
    MoveCounters { n: u8 },
    /// attack: this attack does `amount` damage to 1 of the opponent's Pokémon (W/R only on the Active)
    DamageAny {
        amount: u16,
        #[serde(rename = "where", default)]
        wh: Where,
        #[serde(default)]
        filter: FRef,
    },
    // ---- more attack damage modifiers ----
    BonusIfOppEx { amount: u16 },
    PerBenchBoth { per: u16 },
    PerEnergyBoth { per: u16 },
    CoinUntilTails { per: u16 },
    PerOppEx { per: u16 },
    PerOppPrizesTaken { per: u16 },
    PerMyBasic { per: u16 },
    /// counters on the opponent's Active: per x cards in my hand
    CountersPerHand { per: u8 },
    // ---- "during your opponent's next turn" ----
    OppItemLock,
    OppNoRetreat,
    /// flip; heads: prevent all attack damage to this Pokémon next turn
    CoinProtect,
    Protect,
    // ---- moving Pokémon ----
    /// attack: switch the attacker with my best Benched Pokémon
    SwitchSelf,
    /// attack: put the attacker and all attached cards into my hand ([R5 P4] `discard_attached`: the attached
    /// cards are discarded instead)
    SelfToHand {
        #[serde(default)]
        discard_attached: bool,
    },
    /// ability: shuffle the ability's Pokémon and attached cards into my deck
    ShuffleSelfIntoDeck,
    /// ability: Knock Out the ability's Pokémon (Cursed Blast); gives prizes
    KnockOutSelf,
    /// opponent's Active goes to the Bench; they choose the new Active
    OppSwitchOut,
    /// put up to n matching Pokémon from my discard onto my Bench (heuristic pick)
    BenchFromDiscard { n: u8, #[serde(default)] filter: CardFilter },
    /// put n energy attached to the attacker into my hand
    SelfEnergyToHand { n: u8 },
    /// ability: attach a basic energy of this type from hand to the ability's Pokémon
    AttachFromHand { etype: EType },
    /// discard the Stadium in play (`opp_only`: only the opponent's); X = 1 if one was discarded
    DiscardStadium {
        #[serde(default)]
        opp_only: bool,
    },
    // ---- passive abilities (ability trigger "passive") ----
    /// my Basic Pokémon have no Retreat Cost
    PassiveNoRetreatBasic,
    /// prevent damage (`damage`, default) / effects (`effects`) of the opponent's attacks to my Benched
    /// Pokémon matching `filter`
    PassiveBenchShield {
        #[serde(default = "yes")]
        damage: bool,
        #[serde(default)]
        effects: bool,
        #[serde(default)]
        filter: FRef,
    },
    /// during Checkup, 1 counter on each Pokémon with an Ability (except ones with this passive)
    PassiveCheckupCounters { n: u8 },
    /// this Pokémon takes `amount` less damage from attacks (after W/R)
    /// [R5 P2, F36] `attacker`: only from attackers matching
    PassiveReduce {
        amount: u16,
        #[serde(default)]
        attacker: FRef,
    },
    /// prevent all attack damage to this Pokémon from attackers matching `filter`
    PassiveImmune { filter: CardFilter },
    /// my attackers matching `filter` do `amount` more damage to the opponent's Active
    /// (`self_only`: only this Pokémon's attacks; `vs`: only against a Defending Pokémon matching)
    PassiveBoost {
        amount: u16,
        #[serde(default)]
        filter: CardFilter,
        #[serde(default)]
        self_only: bool,
        #[serde(default)]
        vs: Option<CardFilter>,
        /// [R5 P0] amount × this count (F32): parsed in P0, multiplied in P2's `attack_damage` edit
        #[serde(default, deserialize_with = "de_count_opt")]
        per: Option<Count>,
    },
    // ---- round 2 ----
    /// flat bonus damage (use after SkipUnless for "if …, this attack does N more damage")
    BonusDamage { amount: u16 },
    PerSelfCounter { per: u16 },
    PerOppCounter { per: u16 },
    PerOppBench { per: u16 },
    PerOppHand { per: u16 },
    /// per energy of `etype` attached to all my Pokémon (Colorless = any)
    PerTypeEnergyAll {
        per: u16,
        etype: EType,
        /// also count this type ("each Fire Energy and each Lightning Energy"; an any-type unit counts once)
        #[serde(default)]
        also: Option<EType>,
    },
    /// per energy attached to all of the opponent's Pokémon
    PerOppEnergyAll { per: u16 },
    /// per card matching `filter` in my discard pile
    PerDiscard { per: u16, filter: CardFilter },
    /// the attacker gets a Special Condition
    SelfStatus { status: Status },
    /// during the opponent's next turn this Pokémon takes `amount` less damage
    /// [R5 P2, F36] `attacker`: only damage from attackers matching
    ReduceDamageNext {
        amount: u16,
        #[serde(default)]
        attacker: FRef,
    },
    /// during the opponent's next turn the Defending Pokémon's attacks do `amount` less
    WeakenDefender { amount: u16 },
    /// discard n cards matching `filter` from my hand (ability/attack cost; pair with Require HandHas)
    DiscardFromHand {
        n: u8,
        #[serde(default)]
        filter: CardFilter,
        /// at least this many (default: n, or 0 with `upto`)
        #[serde(default)]
        min: Option<u8>,
        #[serde(default)]
        upto: bool,
        /// discard enough that the hand is below this size (Naveen: "if you can't draw, you can't use")
        #[serde(default)]
        min_to_draw: Option<u8>,
    },
    /// discard the top n cards of the opponent's deck (`per_x`: n × X cards, F32)
    MillOpp {
        n: u8,
        #[serde(default)]
        per_x: bool,
    },
    /// heal `amount` from each of my Pokémon (`where`: Any | Active | Bench)
    HealAll {
        #[serde(default)]
        amount: u16,
        #[serde(default)]
        r#where: Where,
        /// [R5 P5] (F45) all damage; only Pokémon matching `filter`; `side: Both` also the opponent's
        /// Pokémon. The healed Pokémon go into Sel (and `SelAll`); X = Pokémon healed.
        #[serde(default)]
        full: bool,
        #[serde(default)]
        filter: FRef,
        #[serde(default)]
        side: CSide,
    },
    // ---- exactness round ----
    /// flip a coin; later effects branch with SkipUnless Heads / Tails
    Flip,
    /// put n damage counters on my own Active Pokémon
    SelfCounters { n: u8 },
    /// put n damage counters on each of the opponent's Pokémon (`both`: mine too; `filter`: only matching)
    CountersEach {
        n: u8,
        #[serde(default)]
        both: bool,
        #[serde(default)]
        filter: Option<CardFilter>,
    },
    /// heal all damage from the target
    HealFull,
    /// put all energy attached to the target into my hand
    TargetEnergyToHand,
    /// look at the top `look` cards, attach every basic energy of `etype` there; the rest go to the bottom
    AccelFromTop { etype: EType, look: u8 },
    /// attack flags
    NoWeakness,
    IgnoreWR,
    /// damage isn't affected by effects on the opponent's Active (protection, reductions, immunity)
    IgnoreEffects,
    /// passive: my Pokémon matching `filter` take `amount` less damage (doesn't stack per name)
    /// [R5 P2, F36] `prevent`: no damage at all; `attacker`: only from attackers matching; `bench_only`: only
    /// while the holder is on the Bench
    PassiveReduceAll {
        #[serde(default)]
        amount: u16,
        #[serde(default)]
        filter: CardFilter,
        #[serde(default)]
        prevent: bool,
        #[serde(default)]
        attacker: FRef,
        #[serde(default)]
        bench_only: bool,
    },
    // ---- round 1 (FEATURES.md F02-F17) ----
    /// "you may": the player decides (YesNo) whether the next `n` effects happen.
    /// Auto-declined when the next effect can't be done.
    Optional {
        n: u8,
        /// [R5 P4] whose decision it is (F46: `"Opp"`, Lt. Surge's Bargain)
        #[serde(default)]
        who: Side,
        /// [R5 P4] "if not": No skips the n effects and runs the next `else`; Yes runs n and skips `else`
        #[serde(default, rename = "else")]
        els: u8,
    },
    /// the card/ability/attack can only be used if `cond` is false
    RequireNot { cond: Cond },
    /// if `cond` is true, skip the next n effects
    SkipIf { cond: Cond, n: u8 },
    /// attack: if `cond` is false the attack does nothing (it stays usable)
    FailUnless { cond: Cond },
    /// attack flag: Resistance is not applied
    IgnoreResistance,
    /// Knock Out the opponent's Active (`OppActive`) or both Active Pokémon (`BothActive`); not damage.
    /// [R5 P4] F39: `Choose` (1 of `side`'s Pokémon matching `filter`, `bench_only`), `Each` (every matching one),
    /// `LeastHp` (the least remaining HP; ties picked), `Attacker` (the Attacking Pokémon, from a trigger)
    KnockOut {
        #[serde(default)]
        r#where: KoWhere,
        #[serde(default = "sides_opp")]
        side: Sides,
        #[serde(default)]
        filter: FRef,
        #[serde(default)]
        bench_only: bool,
        #[serde(default)]
        except_self: bool,
    },
    /// passive on a Pokémon: it can't attack unless `cond` holds
    CantAttackUnless { cond: Cond },
    /// per Pokémon in play matching `filter` (`side`: Me | Opp)
    PerInPlay {
        per: u16,
        #[serde(default)]
        filter: CardFilter,
        #[serde(default)]
        side: Side,
    },
    /// per card matching `filter` in the opponent's discard pile
    PerOppDiscard {
        per: u16,
        #[serde(default)]
        filter: CardFilter,
    },
    /// per damage counter on my Benched Pokémon matching `filter`
    PerBenchCounters {
        per: u16,
        #[serde(default)]
        filter: CardFilter,
    },
    /// my Active Pokémon gets a Special Condition (trainers / abilities)
    OwnActiveStatus { status: Status },
    /// switch my Active with 1 of my Benched Pokémon matching `filter` (player's choice)
    SwitchOwn {
        #[serde(default)]
        filter: CardFilter,
    },
    /// passive: the Weakness of each of the opponent's Pokémon matching `filter` is `etype`
    PassiveWeakness {
        #[serde(default)]
        filter: CardFilter,
        etype: EType,
    },
    /// attack: during the opponent's next turn this Pokémon has no Weakness
    NoWeaknessNext,
    // ---- round 2 (FEATURES.md F05-F16) ----
    /// attach `n` cards matching `filter` from `from` (Deck | Discard | Hand) to my Pokémon allowed by `to`
    /// (`one_target`: all to 1 Pokémon picked first; `distinct_targets`: each Pokémon at most once;
    /// `per_x`: n = per_x × X). Afterwards X = cards attached, Sel = recipients.
    Attach {
        #[serde(default)]
        from: Src,
        #[serde(default)]
        n: u8,
        #[serde(default)]
        filter: CardFilter,
        #[serde(default)]
        to: AttachTo,
        #[serde(default)]
        one_target: bool,
        #[serde(default)]
        distinct_targets: bool,
        #[serde(default)]
        per_x: u8,
        /// [R5 P5] exactly 1 card to each legal recipient: no early stop while cards and recipients remain (F51)
        #[serde(default)]
        each_target: bool,
    },
    /// put n damage counters on my own Pokémon (`target`: Sel | the effect's own)
    PlaceOwnCounters {
        n: u8,
        #[serde(default)]
        target: EffTarget,
    },
    /// I discard until I have n cards in hand (I choose)
    DiscardTo { n: u8 },
    /// the opponent discards n cards from their hand (they choose)
    OppDiscardFromHand { n: u8 },
    /// draw per × X cards
    DrawX { per: u8 },
    /// flip `flips` coins (a number or a Count, F32; `until_tails`: until a tails, no cap): X = heads
    /// (`count: "Tails"`: X = tails; `who: "Opp"`: the opponent flips)
    CoinCount {
        #[serde(default, deserialize_with = "de_count")]
        flips: Count,
        #[serde(default)]
        until_tails: bool,
        #[serde(default)]
        who: Side,
        #[serde(default)]
        count: CoinFace,
    },
    /// draw until my hand has as many cards as I have Pokémon in play matching `filter`
    DrawUntilInPlay {
        #[serde(default)]
        filter: CardFilter,
    },
    /// attack damage scaler: per × X (X from an earlier counting effect of this attack); `per` may be
    /// negative (F32: final damage ≥ 0)
    PerX { per: i16 },
    /// each player (`both`) / I shuffle the hand and put it on the bottom of the deck; X = cards moved
    HandToBottom {
        #[serde(default)]
        both: bool,
    },
    /// each player (`both`) / I flip a coin: heads draw `heads`, tails draw `tails` (`if_any`: only if X > 0)
    CoinDraw {
        heads: u8,
        tails: u8,
        #[serde(default)]
        both: bool,
        #[serde(default)]
        if_any: bool,
    },
    /// my Prize cards are shuffled onto the bottom of my deck; the top cards become my Prizes
    ReplacePrizes,
    /// discard (or return) energy attached to my / the opponent's Pokémon: the player picks the holder and the card
    DiscardEnergy {
        #[serde(default)]
        who: ESlot,
        #[serde(default = "one")]
        n: u8,
        #[serde(default)]
        filter: CardFilter,
        #[serde(default)]
        min: Option<u8>,
        #[serde(default)]
        upto: bool,
        #[serde(default)]
        all: bool,
        #[serde(default)]
        dest: EDest,
        // ---- FINAL A ----
        /// [Final A] n × X cards (Lugia ex Hyper Whirlpool after `CoinCount{until_tails}`)
        #[serde(default)]
        per_x: bool,
    },
    /// move energy between Pokémon: per unit the player picks the holder, the card, the recipient
    MoveEnergy {
        #[serde(default)]
        from: ESlot,
        #[serde(default)]
        to: ESlot,
        #[serde(default = "one")]
        n: u8,
        #[serde(default)]
        filter: CardFilter,
        #[serde(default)]
        min: Option<u8>,
        #[serde(default)]
        upto: bool,
        /// every unit goes to the same recipient ("to 1 of your Benched Pokémon")
        #[serde(default)]
        one_target: bool,
        /// [R5 P5] every matching card ("move all Energy", F51): `n` / `min` / `upto` are ignored
        #[serde(default)]
        all: bool,
    },
    /// ability: this Pokémon switches with my Active Pokémon
    SwitchSelfIn,
    /// attack: during my next turn this Pokémon can't use this attack; [R5 P3] `until_leaves_active`: until it
    /// leaves the Active Spot (F42, Blaze Blitz)
    LockThisAttackNext {
        #[serde(default)]
        until_leaves_active: bool,
    },
    /// attack: the attacker picks 1 of the Defending Pokémon's attacks; it can't be used next turn
    LockDefenderAttack,
    /// attack: during the opponent's next turn they can't play Pokémon from hand to evolve
    OppEvolveLock,
    /// attack: during the opponent's next turn they can't play Stadium cards
    OppStadiumLock,
    /// passive: the opponent can't play cards matching `filter` from hand (`active_only`: while this is Active)
    PassiveOppCantPlay {
        #[serde(default)]
        filter: CardFilter,
        #[serde(default)]
        active_only: bool,
    },
    /// passive: Pokémon matching `filter` (`side`: Opp | Both, `where`: Active | All) have no Abilities
    /// (`self_active`: only while this Pokémon is Active)
    PassiveAbilityLock {
        #[serde(default)]
        side: Sides,
        #[serde(rename = "where", default)]
        wh: LockWhere,
        #[serde(default)]
        filter: CardFilter,
        #[serde(default)]
        self_active: bool,
        /// [R5 P5] only while this Pokémon is on the Bench (F52 Sticky Bind)
        #[serde(default)]
        bench_holder: bool,
    },
    /// passive: damage counters can't be moved (both sides)
    PassiveNoCounterMove,
    /// this turn: when the opponent's Active is KO'd by damage from an attack of my Pokémon matching
    /// `attacker`, take n more Prizes
    TurnPrizeBonus {
        n: u8,
        #[serde(default)]
        attacker: CardFilter,
    },
    /// attack: take n more Prizes for each opponent's Pokémon KO'd by damage from this attack
    ExtraPrizeIfKo { n: u8 },
    /// stadium passive: Pokémon matching `filter` (`has_energy`: with any energy attached) can't be
    /// affected by Special Conditions (and recover from them)
    NoStatus {
        #[serde(default)]
        filter: CardFilter,
        #[serde(default)]
        has_energy: bool,
    },
    /// passive: this Pokémon can't be affected by these Special Conditions (empty = all)
    PassiveStatusImmune {
        #[serde(default, deserialize_with = "de_statuses")]
        statuses: u8,
    },
    /// the target (if Active) recovers from all Special Conditions
    CureStatus,
    /// my Active recovers from 1 Special Condition of the player's choice
    CureOne,
    /// attack: the attacker recovers from all Special Conditions
    SelfCure,
    /// the opponent's Active Pokémon gets a Special Condition (trainers)
    OppStatus { status: Status },
    /// gust with the target picked by the player (also inside Trainers)
    GustChoose,
    /// discard up to n Pokémon Tools from Pokémon of `sides` (the player picks)
    DiscardTools {
        #[serde(default = "one")]
        n: u8,
        #[serde(default)]
        upto: bool,
        #[serde(default)]
        sides: Sides,
        /// [R5 P5] only from these Pokémon (overrides `sides`, F50)
        #[serde(default)]
        who: Option<ESlot>,
        /// [R5 P5] every Tool there, no choice; X = Tools discarded
        #[serde(default)]
        all: bool,
    },
    /// discard the Tool of the target opponent's Pokémon
    DiscardTargetTool,
    /// put the target Pokémon of mine and all attached cards into my hand
    ToHand,
    /// attack: shuffle 1 of my Benched Pokémon (player's pick) and attached cards into my deck
    ShuffleOwnBench,
    /// switch the target in-play Basic with a Basic matching `filter` from my discard pile
    SwapFromDiscard {
        #[serde(default)]
        filter: CardFilter,
    },
    /// switch the target Pokémon with a Pokémon matching `filter` from my deck (it goes into the deck)
    SwapFromDeck {
        #[serde(default)]
        filter: CardFilter,
    },
    /// my turn ends (after the effect list; stadium actions)
    EndTurn,
    // ---- round 3 (FEATURES.md F18-F24) ----
    /// attack: during the opponent's next turn prevent damage (`damage`) / effects (`effects`) of attacks from
    /// the opponent's Pokémon matching `attacker` done to this Pokémon (`coin`: only if heads)
    Shield {
        #[serde(default)]
        damage: bool,
        #[serde(default)]
        effects: bool,
        #[serde(default)]
        attacker: FRef,
        #[serde(default)]
        coin: bool,
        /// [R5 P2, F36] only damage of this much or less is prevented (0 = all)
        #[serde(default)]
        max_damage: u16,
        /// [R5 P2, F36] team shield: each of my Pokémon matching `team` instead of this one (Player
        /// `team_shield_*`); `while_active`: it ends when this Pokémon is no longer my Active
        #[serde(default)]
        team: FRef,
        #[serde(default)]
        while_active: bool,
    },
    /// trainer: the same for the target Pokémon of mine (not an attack effect: stays on the Bench)
    ShieldTarget {
        #[serde(default)]
        damage: bool,
        #[serde(default)]
        effects: bool,
        #[serde(default)]
        attacker: FRef,
    },
    /// passive: prevent all effects of the opponent's Pokémon's attacks / abilities (`from`) done to this
    /// Pokémon (attacks: only from attackers matching `attacker`)
    PassivePreventEffects {
        #[serde(default = "fx_attacks", deserialize_with = "de_fx")]
        from: u8,
        #[serde(default)]
        attacker: FRef,
        /// [R5 P5] for all of my Pokémon, not only this one (Rhyperior Wide Wall, F52)
        #[serde(default)]
        all_mine: bool,
    },
    /// passive: prevent all effects of the opponent's attacks done to my Pokémon matching `filter`
    PassivePreventEffectsAll {
        #[serde(default)]
        filter: FRef,
    },
    /// stadium: no damage counters are put on Benched Pokémon by effects of the opponent's attacks / abilities
    NoBenchCounters,
    /// passive: this Pokémon gets +amount HP (`per`: amount × this count, F32 §10; self = this Pokémon;
    /// multiplied in `hp()` since the R5 final pass)
    PassiveHp {
        amount: u16,
        #[serde(default, deserialize_with = "de_hp_per")]
        per: Option<Count>,
    },
    /// stadium: attacks of Pokémon matching `filter` do `amount` more damage to the opponent's Active
    StadiumBoost {
        amount: u16,
        #[serde(default)]
        filter: FRef,
    },
    /// tool: the holder takes `amount` less damage from attacks of attackers matching `vs` (after W/R);
    /// `discard_after`: then discard this card
    ToolReduce {
        amount: u16,
        #[serde(default)]
        vs: FRef,
        #[serde(default)]
        discard_after: bool,
    },
    /// trainer: during the opponent's next turn my Pokémon matching `filter` take `amount` less damage
    TeamReduceNext {
        amount: u16,
        #[serde(default)]
        filter: FRef,
    },
    /// passive: when this Pokémon is damaged by an attack, flip a coin; heads: prevent that damage
    PassiveCoinPrevent,
    /// passive: if this Pokémon would be KO'd by damage from an attack, it is not and its remaining HP
    /// becomes 10 (`full_hp_only`: only from full HP; `coin`: only if heads)
    PassiveSurvive {
        #[serde(default)]
        full_hp_only: bool,
        #[serde(default)]
        coin: bool,
    },
    /// tool: the same for the holder (`discard_after`: then discard this card)
    ToolSurvive {
        #[serde(default)]
        full_hp_only: bool,
        #[serde(default)]
        discard_after: bool,
    },
    /// passive: this Pokémon's attack `attack` (all if absent) costs n Colorless less; `per: "OppPrizesTaken"`:
    /// n + 1 per Prize the opponent has taken; `per: Count` (F32): n × count; `n >= 99`: ignore all Colorless
    /// (applied after every Colorless addition)
    CostLess {
        #[serde(default)]
        attack: Option<Name32>,
        #[serde(default)]
        n: u8,
        #[serde(default, deserialize_with = "de_cost_per")]
        per: Option<CostPer>,
    },
    /// passive: this Pokémon's attack `attack` (all if absent) costs `cost` instead
    CostSet {
        #[serde(default)]
        attack: Option<Name32>,
        #[serde(deserialize_with = "de_cost")]
        cost: [u8; N_TYPES],
    },
    /// stadium: attacks of Pokémon matching `filter` cost `delta` Colorless more (negative: less)
    StadiumCost {
        delta: i8,
        #[serde(default)]
        filter: FRef,
    },
    /// tool: the holder's attacks cost `delta` more (`symbol`: Colorless, or Any = "1 Energy of any type
    /// less"); `cond`: only while it holds
    ToolCost {
        delta: i8,
        #[serde(default)]
        symbol: CostSym,
        #[serde(default)]
        cond: Option<Cond>,
    },
    /// attack: during the opponent's next turn the Defending Pokémon's attacks / Retreat cost more Colorless
    DefenderCostUp {
        #[serde(default)]
        attack: u8,
        #[serde(default)]
        retreat: u8,
    },
    /// stadium: Pokémon matching `filter` have a Retreat Cost of `set`
    StadiumRetreat {
        // ---- FINAL A ---- `set` is optional (NO_SET); `delta`: Colorless more / less (Paradise Resort: -1)
        #[serde(default = "no_set")]
        set: u8,
        #[serde(default)]
        filter: FRef,
        #[serde(default)]
        delta: i8,
    },
    /// tool: while the holder is Active, both Active Pokémon's Retreat Cost is `delta` Colorless more
    ToolRetreatBoth { delta: u8 },
    /// attack: during the opponent's next turn, if this Pokémon is damaged by an attack, n counters on the
    /// Attacking Pokémon
    /// [R5 P2, F37] `equal`: counters equal to the damage taken (/ 10)
    RetaliateNext {
        #[serde(default)]
        counters: u8,
        #[serde(default)]
        equal: bool,
    },
    /// trigger: the Attacking Pokémon (if Active) gets a Special Condition
    StatusAttacker { status: Status },
    /// trigger: the holder's owner moves an Energy from the Attacking Pokémon to 1 of its owner's Benched Pokémon
    MoveAttackerEnergyToBench,
    /// passive: each of my energy cards matching `filter` provides `provides_each` units of its type
    /// (doesn't stack: the first working one applies)
    PassiveEnergyBoost {
        #[serde(default)]
        filter: FRef,
        provides_each: u8,
    },
    /// passive: this Pokémon may use an attack twice in a turn
    AttackTwice,
    /// attack (pass 0): the attack's damage goes to 1 of the opponent's Pokémon picked by the attacker
    /// (`where`: Any | Bench); `per_target_counter`: plus that much per counter on the target
    ToTarget {
        #[serde(rename = "where", default)]
        wh: Where,
        #[serde(default)]
        per_target_counter: u16,
    },
    /// attack: `amount` damage to each of `targets` picks among the opponent's Pokémon (`distinct`: different
    /// Pokémon; else repeats add up); W/R only on the Active unless `ignore_wr`; `ignore_fx_all`: not
    /// affected by any effects on the targets
    DamageMulti {
        targets: u8,
        amount: u16,
        #[serde(rename = "where", default)]
        wh: Where,
        #[serde(default = "yes")]
        distinct: bool,
        #[serde(default)]
        ignore_wr: bool,
        #[serde(default)]
        ignore_fx_all: bool,
    },
    /// attack: multiply the damage counters on each of `targets` opponent's Pokémon (picked) by `factor`
    MultiplyCounters { targets: u8, factor: u8 },
    /// attack: shuffle `targets` of the opponent's Benched Pokémon (picked) and attached cards into their deck
    ShuffleOppBench {
        targets: u8,
        // ---- FINAL A ---- the opponent's Active may be picked too (Shiftry Reversing Gust)
        #[serde(default)]
        active: bool,
    },
    /// move damage counters from a picked Pokémon (`from`, matching `from_filter`) to a picked one (`to`):
    /// `all` of them, or 1 counter per pick pair until the player stops
    MoveCountersChoose {
        from: ESlot,
        to: ESlot,
        #[serde(default)]
        all: bool,
        #[serde(default)]
        from_filter: FRef,
    },
    // ---- round 4 (FEATURES.md F25-F27) ----
    /// attack: choose 1 attack of a card from `from` (matching `filter`) and use it as this attack (F25).
    /// The copied attack's cost is not paid; attacks that copy are not offered (depth 1); `optional`:
    /// "you may" (an extra option declines). Nothing to copy: the attack does nothing.
    CopyAttack {
        from: CopyFrom,
        #[serde(default)]
        filter: FRef,
        /// OppTop: how many cards are revealed
        #[serde(default)]
        look: u8,
        #[serde(default)]
        optional: bool,
    },
    /// passive: this Pokémon (as the Active) can use the attacks of my Benched Pokémon matching `filter`,
    /// paying their costs itself (Mew ex Memory Helix)
    PassiveUseBenchAttacks {
        #[serde(default)]
        filter: FRef,
    },
    /// stadium: Pokémon matching `filter` can evolve into cards matching `into` during the turn they are
    /// played, except during their owner's first turn (Forest of Vitality)
    EvolveAnytime {
        #[serde(default)]
        filter: FRef,
        #[serde(default)]
        into: FRef,
    },
    /// passive (with Require conditions): this Pokémon can evolve during my first turn or the turn it is played
    PassiveEvolveEarly,
    /// passive: this Pokémon can evolve into any card matching `filter` played from hand onto it (Rainbow DNA)
    PassiveEvolvesInto { filter: FRef },
    /// search my deck for a card matching `filter` that evolves from the target and put it onto it (F26):
    /// `target` Self (the effect's own Pokémon) | Sel (the first Pokémon in Sel) | Choose (up to `n` of my
    /// Pokémon matching `pokemon` in `where`, picked one after another). Choose respects the evolution timing
    /// rules unless `ignore_turn`; X = Pokémon evolved, Sel = the evolved Pokémon.
    EvolveFromDeck {
        #[serde(default)]
        target: EvoTarget,
        /// where the Evolution card comes from: Deck (default) | Hand (Phantump)
        #[serde(default)]
        from: Src,
        #[serde(default)]
        filter: FRef,
        #[serde(default = "one")]
        n: u8,
        #[serde(rename = "where", default)]
        wh: Where,
        #[serde(default)]
        pokemon: FRef,
        #[serde(default)]
        ignore_turn: bool,
    },
    /// devolve evolved Pokémon matching `filter` (F26): the highest Stage card (`any_number`: the player
    /// picks how many Evolution cards) goes to the owner's hand / deck (`dest`). `side` Own | Opp,
    /// `target`: Target (the Trainer's target) | Choose (1, picked) | Active | All.
    Devolve {
        #[serde(default)]
        side: Side,
        #[serde(default)]
        target: DevolveTarget,
        #[serde(default)]
        filter: FRef,
        #[serde(default)]
        any_number: bool,
        #[serde(default = "edest_hand")]
        dest: EDest,
    },
    /// stadium: each player for whom `cond` holds can have up to `n` Pokémon on their Bench (F27)
    BenchSize {
        n: u8,
        #[serde(default)]
        cond: Option<Cond>,
    },
    /// ability used from hand (`Trigger::InHand`): put this Pokémon onto my Bench
    BenchSelfFromHand,
    /// passive: my evolved Active can use the attacks of the Evolution cards under it (Relicanth Memory Dive)
    PassiveUsePrevEvoAttacks,
    /// attack marker: usable during the first turn of the player going first (Exeggcute)
    FirstTurnAttack,
    /// attack scaler: `per` for each of my Benched Pokémon with Energy of type `etype` attached (Flame Legion)
    PerBenchWithEnergy { per: u16, etype: EType },
    /// attack: during my next turn the Defending Pokémon takes `amount` more damage from attacks (after W/R)
    DefenderVulnerableNext { amount: u16 },
    /// attack: during the opponent's next turn, each Trainer they play from hand works only on heads (else it is
    /// discarded instead) (Quaking Fist)
    OppTrainerCoinNext,
    /// ability marker: this card can't be played from hand to evolve or be put into play by other effects
    /// than a swap (Palafin ex Hero's Spirit)
    PlayOnlyBySwap,
    // ---- round 5 (FEATURES_R5.md F30-F57) ----
    /// [P0] attack marker: the next `n` effects resolve "before doing damage" (pass 0, F30 a)
    BeforeDamage { n: u8 },
    // Each package adds its ops below its own anchor (and nowhere else in this enum).
    // ---- R5 P1 ---- counts, conditions, filters (F31, F32, F57a)
    /// X = clamp(count, 0, 255) (F32; an X producer: before a later `PerX` it resolves in pass 0)
    CountX {
        #[serde(deserialize_with = "de_count")]
        count: Count,
    },
    /// passive (GAP-A, Antique Root Fossil): attacks of the opponent's Pokémon matching `filter` cost
    /// `delta` Colorless more (each working copy adds)
    PassiveOppCost {
        delta: i8,
        #[serde(default)]
        filter: FRef,
    },
    /// each player discards the top n cards of their deck; X = milled cards matching `count` (Ground Burn)
    MillBoth {
        n: u8,
        #[serde(default)]
        count: FRef,
    },
    // ---- R5 P2 ---- damage pipeline, counters, Checkup (F34-F38, F53)
    /// attack (F34): `amount` damage to each Pokémon of `side` (Opp / Own / Both) in `where` matching `filter`
    /// (the set is fixed before the first hit); `except_self`: not the attacker; `ignore_wr`: no W/R on the
    /// opponent's Active; `coin`: one flip per target, damage on heads; `amount_per_x`: one hit of amount × X
    DamageEach {
        amount: u16,
        #[serde(default = "sides_opp")]
        side: Sides,
        #[serde(rename = "where", default)]
        wh: Where,
        #[serde(default)]
        filter: FRef,
        #[serde(default)]
        except_self: bool,
        #[serde(default)]
        ignore_wr: bool,
        #[serde(default)]
        coin: bool,
        #[serde(default)]
        amount_per_x: bool,
    },
    /// attack / ability (F35): put counters on the opponent's Pokémon until its remaining HP is `hp`
    /// (Active, or each Benched Pokémon separately); counters, not damage
    CountersToHp {
        hp: u16,
        #[serde(rename = "where", default)]
        wh: CtWhere,
    },
    /// stadium (F36 step 5): Pokémon matching `filter` (both players') take `amount` less damage from attacks
    /// of the opponent's Pokémon matching `attacker` (`prevent`: no damage at all)
    StadiumReduce {
        #[serde(default)]
        amount: u16,
        #[serde(default)]
        prevent: bool,
        #[serde(default)]
        filter: FRef,
        #[serde(default)]
        attacker: FRef,
    },
    /// passive (F36): prevent attack damage to this Pokémon if it is `n` or more (after all modifiers)
    PassivePreventIfGe { n: u16 },
    /// passive (F36 step 2): attacks of the opponent's Active (matching `attacker`) do `amount` less damage
    /// (before W/R)
    PassiveWeakenOpp {
        amount: u16,
        #[serde(default)]
        attacker: FRef,
    },
    /// passive (F36 step 3): Weakness of both Active Pokémon is ×`factor`
    PassiveWeaknessMult { factor: u8 },
    /// passive (F36 step 5): damage of this Pokémon's attacks isn't affected by effects on the opponent's Active
    PassiveIgnoreEffects,
    /// passive (F36): my Pokémon matching `filter` get +`amount` HP
    PassiveHpAll {
        amount: i16,
        #[serde(default)]
        filter: FRef,
    },
    /// passive (F36): this Pokémon is these types (replaces its printed type)
    PassiveTypes {
        #[serde(deserialize_with = "de_type_mask")]
        types: u16,
    },
    /// attack (F36): until the end of my next turn the Defending Pokémon's Weakness is `etype`
    DefenderWeakness { etype: EType },
    /// attack (F36): during my next turn this Pokémon's attacks (`this_attack`: only this attack) do `amount`
    /// more damage to the opponent's Active (before W/R)
    BoostNext {
        amount: u16,
        #[serde(default)]
        this_attack: bool,
        /// only the attack with this name (Watchog Focus Energy: "Hyper Fang's base damage is 240" =
        /// amount 160 on Hyper Fang)
        #[serde(default)]
        attack: Option<Name32>,
    },
    /// ability (F36): during this turn this Pokémon's attacks do `amount` more damage to the opponent's
    /// Active (before W/R)
    BoostThisTurn { amount: u16 },
    /// attack (F36): during the opponent's next turn this Pokémon takes `amount` more damage from attacks
    /// (after W/R)
    SelfVulnerableNext { amount: u16 },
    /// tool / energy (F36 step 5): prevent all damage from the opponent's attacks to the holder while it is
    /// in `where`
    ToolShield {
        #[serde(default = "yes")]
        damage: bool,
        #[serde(rename = "where", default)]
        wh: Where,
    },
    /// tool (F53): once per turn after the holder's attack flipped coins (before damage), its owner may
    /// flip all of them again
    ToolReflip {
        #[serde(default)]
        once_per_turn: bool,
    },
    /// passive / stadium (F38): during Pokémon Checkup `n` more counters on each Pokémon of `side`
    /// (relative to the holder / to both for a Stadium) matching `filter` and affected by `status`
    /// (no status: every matching Pokémon); `active_only`: the holder must be the Active
    CheckupExtra {
        #[serde(default)]
        status: Option<Status>,
        n: u8,
        #[serde(default)]
        side: Sides,
        #[serde(default)]
        filter: FRef,
        #[serde(default)]
        active_only: bool,
    },
    /// on-damaged list (F37): discard the Tool / Energy whose list runs, if the previous `DamageAttacker`
    /// placed counters
    DiscardSource,
    /// attack (F38): the attacker chooses 1 of the Special Conditions in `options` (default all) for the
    /// opponent's Active
    StatusChoose {
        #[serde(default = "all_statuses", deserialize_with = "de_statuses")]
        options: u8,
    },
    // ---- R5 P3 ---- turn structure, triggers, locks (F42-F44, F47)
    /// [P3] passive: Retreat Cost modifier (F44). Applies to the Pokémon of `side` (Me = the holder's owner)
    /// matching `filter`, in `where` (Active / Bench / Any), only the holder itself if `self_only`, only while
    /// the holder is on the Bench if `bench_only`. `delta` (+/-) or `set` (applied last).
    PassiveRetreat {
        #[serde(default)]
        set: Option<u8>,
        #[serde(default)]
        delta: i8,
        #[serde(default)]
        side: Side,
        #[serde(rename = "where", default)]
        wh: Where,
        #[serde(default)]
        filter: FRef,
        #[serde(default)]
        self_only: bool,
        #[serde(default)]
        bench_only: bool,
    },
    /// [P3] passive: when the opponent's Active retreats they flip a coin; tails, no Energy is discarded and
    /// no switch happens (the retreat for the turn is used). Doesn't stack (F44, Slimy Sliding)
    PassiveRetreatCoin,
    /// [P3] passive: the opponent's Active Pokémon can't be healed (F42, Life-Locked)
    PassiveNoHeal {
        #[serde(rename = "where", default)]
        wh: NoHealWhere,
    },
    /// [P3] attack / Trainer: the opponent can't play Supporter cards from hand during their next turn (F42)
    OppSupporterLock,
    /// [P3] attack: during my next turn this Pokémon (the attacker) can't retreat (F42)
    SelfNoRetreatNext,
    /// [P3] attack: during the next turn of `side` (Me: my next turn; Opp: the opponent's next turn) that
    /// player's Pokémon matching `filter` (read live) can't attack (F42)
    AttackLockNext {
        #[serde(default)]
        side: Side,
        #[serde(default)]
        filter: FRef,
    },
    /// [P3] attack / Trainer: during the next turn of `side`, that player's Active Pokémon matching `filter`
    /// (read live) can't retreat (F42, Roxie's Performance)
    RetreatLockNext {
        #[serde(default)]
        side: Side,
        #[serde(default)]
        filter: FRef,
    },
    /// [P3] passive: if I go first, this Pokémon can attack during my first turn (F47)
    PassiveFirstTurnAttack,
    /// [P3] ability marker: during setup this card may be put face down in the Active Spot (any stage) (F47)
    SetupActiveAnyStage,
    /// [P3] attack: during the opponent's next turn the Defending Pokémon can't attack (`attack`), needs
    /// `smokescreen_coins` heads to attack (`smokescreen`; tails: the attack does nothing), can't get Energy
    /// attached from hand (`attach_from_hand`), or ends its owner's turn when they attach Energy from hand
    /// to it (`end_turn_on_attach`) (F42)
    DefenderLock {
        #[serde(default)]
        attack: bool,
        #[serde(default)]
        smokescreen: bool,
        #[serde(default = "one_u8")]
        smokescreen_coins: u8,
        #[serde(default)]
        attach_from_hand: bool,
        #[serde(default)]
        end_turn_on_attach: bool,
    },
    /// [P3] attack: during the opponent's next turn, whenever they attach an Energy card from hand to the
    /// Defending Pokémon, put `counters` damage counters on it (F43, Electrified Incisors)
    DefenderTrap { counters: u8 },
    /// [P3] the next `n` effects (the rest of the list) run later, at `when` (F42). `on`: Defending (only if
    /// the Defending Pokémon is still the opponent's Active and hasn't moved / evolved) or Player.
    Delayed {
        when: DelayWhen,
        n: u8,
        #[serde(default)]
        on: DelayOn,
    },
    /// [P3] stadium: Confused Pokémon stay Confused when they evolve or devolve (Dizzying Valley)
    KeepConfusion,
    /// [P3] trigger effects (F43): on the Pokémon of the event (`Game.ev_side`, `ev_slot`)
    EventCounters { n: u8 },
    EventHeal { amount: u16 },
    EventStatus { status: Status },
    // ---- R5 P4 ---- removal, Prizes, hands, zones, hidden info (F33, F39, F40, F46, F49)
    /// [P4] F33: random cards of the opponent's hand go to `dest` (Discard | Deck (shuffled) | Bottom): `n`
    /// cards, or until they have `until` cards, or (`per_x`) X cards. Not a choice. X = cards moved.
    OppHandRandom {
        #[serde(default)]
        n: u8,
        #[serde(default)]
        until: Option<u8>,
        #[serde(default)]
        per_x: bool,
        #[serde(default)]
        dest: HandDest,
        /// the card is shown (F29 `seen`)
        #[serde(default)]
        reveal: bool,
    },
    /// [P4] F39: `who` (OppActive | Self) and its attached cards go to the discard pile: not a Knock Out, no Prizes
    DiscardFromPlay {
        #[serde(default)]
        who: ESlot,
    },
    /// [P4] F39: the effect's own Pokémon goes on top of (`top`) / into its owner's deck; `discard_attached`
    SelfToDeck {
        #[serde(default)]
        top: bool,
        #[serde(default)]
        discard_attached: bool,
    },
    /// [P4] F39 passive: when this Pokémon (or, with `ko`, my Pokémon matching `ko`) is Knocked Out (`by_attack`:
    /// by damage from an attack), its Pokémon cards (or the attached cards matching `cards`) go to `dest`
    PassiveKoTo {
        #[serde(default = "edest_hand")]
        dest: EDest,
        #[serde(default)]
        by_attack: bool,
        #[serde(default)]
        cards: FRef,
        #[serde(default)]
        ko: FRef,
        /// [FINAL C] "you may": the owner answers Yes / No after the Knock Out (the cards go to the discard
        /// pile first and come back on Yes; Huntail Diver's Catch)
        #[serde(default)]
        optional: bool,
    },
    /// [P4] F40 passive: Prize modifier on a Knock Out. `side` Me: Pokémon of mine KO'd (`self_only`: this one;
    /// `ko`: matching) give `delta` (or `set`) Prizes to the taker; Opp: my opponent's Pokémon KO'd (`where`,
    /// `ko`) give me `delta` more (`coin`: on heads; `by_self`: KO'd by this Pokémon's attack). `by`: the
    /// attacker matches; `by_attack`: only a KO by damage from an attack. `no_stack` (ability): once per name.
    PassivePrize {
        #[serde(default)]
        delta: i8,
        #[serde(default)]
        set: Option<u8>,
        #[serde(default)]
        side: Side,
        #[serde(default)]
        ko: FRef,
        #[serde(default)]
        by: FRef,
        #[serde(default)]
        by_attack: bool,
        #[serde(default)]
        self_only: bool,
        #[serde(default)]
        by_self: bool,
        #[serde(rename = "where", default)]
        wh: Where,
        #[serde(default)]
        coin: bool,
    },
    /// [P4] F40 stadium: a Pokémon matching `ko` (KO'd by an attacker matching `by`; `by_attack`) gives `delta` Prizes
    StadiumPrize {
        delta: i8,
        #[serde(default)]
        ko: FRef,
        #[serde(default)]
        by: FRef,
        #[serde(default)]
        by_attack: bool,
    },
    /// [P4] F40: take n Prize cards (`both`: each player, the current one first); a player with none left wins
    TakePrizes {
        #[serde(default = "one")]
        n: u8,
        #[serde(default)]
        both: bool,
    },
    /// [P4] F40: the effect's player wins the game
    WinGame,
    /// [P4] F46: the next n effects are done by the opponent (their zones, their choices)
    ByOpp { n: u8 },
    /// [P4] F46: use the effect of a Trainer (Supporter) from `from` (OppHand | MillTop) matching `filter` as this
    /// effect; the card stays where it is (it is not played). `optional`: the player may decline.
    UseTrainer {
        #[serde(default)]
        from: UseFrom,
        #[serde(default)]
        filter: FRef,
        #[serde(default)]
        optional: bool,
        /// [Final B] a Supporter with modes (each legal mode is an option) or a discard cost (the player
        /// discards that many cards from hand first) may be used too (Supernatural Shapeshifter)
        #[serde(default)]
        costs: bool,
    },
    /// [P4] F49: the opponent shuffles their deck
    OppShuffleDeck,
    /// [P4] F49: the opponent reveals their hand (it becomes known)
    RevealOppHand,
    /// [P4] F49: turn 1 of my face-down Prize cards face up (`optional`: you may); X = 1 if one was
    PrizeFaceUp {
        #[serde(default)]
        optional: bool,
    },
    /// [P4] F49 (Bother-Bot): a random face-down Prize of the opponent turns face up, a random card of their hand
    /// is revealed; the player may have them switched
    PrizeHandSwap,
    /// [P4] F49 (Gumshoos): switch a card from my hand with the top card of my deck
    HandTopSwap,
    /// [P4] F49 passive: Pokémon in play of `side` (Opp: my opponent's) and their attached cards can't be put into
    /// their owner's hand
    PassiveNoReturnToHand {
        #[serde(default = "side_opp")]
        side: Side,
    },
    // ---- R5 P5 ---- attached cards, Trainers, fossils, small ops (F45, F48, F50-F52, F54)
    /// [P5] internal (the loader gives a `play_as` Item this effect list, F48): the Item is put onto my
    /// Bench as its Pokémon twin
    PlayAsPokemon,
    /// [P5] tool: the holder can't be affected by these Special Conditions (empty = all) and recovers from
    /// them (Ancient Booster Energy Capsule, F52)
    ToolStatusImmune {
        #[serde(default = "all_statuses", deserialize_with = "de_statuses")]
        statuses: u8,
    },
    // ---- FINAL C ----
    /// [FINAL C] passive (Rotom ex Multi Adapter): each of my Pokémon matching `filter` may have up to 2
    /// Pokémon Tools attached (copies don't add up). When it stops working, the owner discards Tools from
    /// those Pokémon until only 1 remains on each (their choice).
    PassiveToolSlots {
        #[serde(default)]
        filter: FRef,
    },
    // ---- FINAL A ----
    /// [Final A] gust (abilities, attacks, Trainers): the player picks 1 of the opponent's Benched Pokémon
    /// matching `filter` (Ledian Glittering Star Pattern `{"hp_left_le": 90}`); `optional`: "you may" (the
    /// player may stop instead of picking)
    GustFilter {
        #[serde(default)]
        filter: FRef,
        #[serde(default)]
        optional: bool,
    },
    /// [Final A] attack: put 1 of my Benched Pokémon (the attacker's pick) and all attached cards into my
    /// hand (Swoobat Happy Return)
    BenchToHand,
    /// [Final A] attack: during my next turn, if the Defending Pokémon is Knocked Out (by anything), take `n`
    /// more Prize cards (Ribombee Plentiful Pollen). Ends when it leaves the Active Spot / evolves.
    DefenderKoPrizeNext { n: u8 },
    /// [Final A] stadium: whenever a Pokémon (either player's) is healed, the amount healed is multiplied by
    /// `factor` (Legendary Trench: 2)
    HealMult { factor: u8 },
    // ---- FINAL B ---- hidden information, reveals (Final round B)
    /// [Final B] look at the top `look` cards of the opponent's deck: the player knows them (in order) until
    /// their deck is shuffled (Mischievous Tentacles)
    PeekOppTop {
        #[serde(default = "one")]
        look: u8,
    },
    /// [Final B] look at 1 of the opponent's face-down Prize cards (the player picks which): known to the
    /// player from then on (Searching Eyes)
    LookPrize,
    /// [Final B] reveal the bottom `n` cards of my deck: X = the revealed cards matching `count`; the ones
    /// matching `keep` are shuffled back into my deck (no shuffle if none), the others are discarded (Bug Out)
    RevealBottom {
        n: u8,
        #[serde(default)]
        count: FRef,
        #[serde(default)]
        keep: FRef,
    },
}

fn edest_hand() -> EDest {
    EDest::Hand
}

/// [R5 P4] `OppHandRandom.dest`
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Deserialize)]
pub enum HandDest {
    #[default]
    Discard,
    /// shuffled into the deck
    Deck,
    Bottom,
}

/// [R5 P4] `UseTrainer.from`
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Deserialize)]
pub enum UseFrom {
    /// a card of the opponent's (revealed) hand
    #[default]
    OppHand,
    /// discard the top card of my deck; use it if it matches
    MillTop,
}

fn side_opp() -> Side {
    Side::Opp
}

/// `CopyAttack.from`
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
pub enum CopyFrom {
    /// my Benched Pokémon
    OwnBench,
    /// the opponent's Active Pokémon
    OppActive,
    /// any of the opponent's Pokémon in play
    OppInPlay,
    /// discard the top card of my deck; copy from it if it matches
    MillTop,
    /// reveal the top `look` cards of the opponent's deck (then shuffle them back)
    OppTop,
}

/// `EvolveFromDeck.target`
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Deserialize)]
pub enum EvoTarget {
    #[default]
    #[serde(rename = "Self")]
    Itself,
    Sel,
    Choose,
}

/// `Devolve.target`
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Deserialize)]
pub enum DevolveTarget {
    #[default]
    Target,
    Choose,
    Active,
    All,
}

/// `CostLess.per`: `"OppPrizesTaken"` (adds 1 per Prize the opponent has taken to `n`: Blood Moon) or a
/// `Count` (R5 P1, F32: the reduction is `n × count`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum CostPer {
    OppPrizesTaken,
    Count(Count),
}

fn de_cost_per<'de, D: Deserializer<'de>>(d: D) -> Result<Option<CostPer>, D::Error> {
    let v = serde_json::Value::deserialize(d)?;
    match v.as_str() {
        _ if v.is_null() => Ok(None),
        Some("OppPrizesTaken") => Ok(Some(CostPer::OppPrizesTaken)),
        Some(o) => Err(serde::de::Error::custom(format!("per: {o} (\"OppPrizesTaken\" or a Count)"))),
        None => count_from_value(v).map(|c| Some(CostPer::Count(c))).map_err(serde::de::Error::custom),
    }
}

/// `CoinCount.count`: which face X counts (R5 P1)
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Deserialize)]
pub enum CoinFace {
    #[default]
    Heads,
    Tails,
}

/// `PassiveHp.per` (R5 P1 parses it; the R5 final pass multiplies it in `hp()` and removed the guard)
fn de_hp_per<'de, D: Deserializer<'de>>(d: D) -> Result<Option<Count>, D::Error> {
    de_count_opt(d)
}

impl Effect {
    /// [R5 P1] reads a `Count` beyond Const / X (sets `Feat.counts`; informational)
    pub fn uses_count(&self) -> bool {
        let cmp = |c: &Cond| matches!(c, Cond::Cmp { .. });
        match self {
            Effect::CountX { .. } | Effect::MillBoth { .. } => true,
            Effect::CostLess { per: Some(CostPer::Count(_)), .. } | Effect::PassiveBoost { per: Some(_), .. } => true,
            Effect::CoinCount { flips, until_tails, .. } => *until_tails || !matches!(flips, Count::Const { .. }),
            Effect::SkipUnless { cond, .. } | Effect::SkipIf { cond, .. } | Effect::Require { cond } | Effect::RequireNot { cond } | Effect::FailUnless { cond } | Effect::CantAttackUnless { cond } => cmp(cond),
            _ => false,
        }
    }
}

/// Attack field `cost_if` (R5 P1, F32 §10): the attack costs `cost` instead while `cond` holds.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CostIf {
    pub cond: Cond,
    #[serde(deserialize_with = "de_cost")]
    pub cost: [u8; N_TYPES],
}

/// `ToolCost.symbol`
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Deserialize)]
pub enum CostSym {
    #[default]
    Colorless,
    Any,
}

fn one() -> u8 {
    1
}

// ---- FINAL A ----
/// `StadiumRetreat.set` absent
pub const NO_SET: u8 = u8::MAX;
fn no_set() -> u8 {
    NO_SET
}

// ---- R5 P2: helper types of the damage / counters / Checkup ops ----

fn sides_opp() -> Sides {
    Sides::Opp
}

fn all_statuses() -> u8 {
    0x1f
}

/// `"types": ["Fighting","Metal"]` as a bit mask (PassiveTypes).
fn de_type_mask<'de, D: Deserializer<'de>>(d: D) -> Result<u16, D::Error> {
    let v: Vec<EType> = Vec::deserialize(d)?;
    Ok(v.iter().fold(0u16, |m, t| m | 1 << *t as u16))
}

/// `CountersToHp.where`
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Deserialize)]
pub enum CtWhere {
    #[default]
    Active,
    EachBench,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Deserialize)]
pub enum KoWhere {
    #[default]
    OppActive,
    BothActive,
    // ---- R5 P4 ----
    Choose,
    Each,
    LeastHp,
    Attacker,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Deserialize)]
pub enum Side {
    #[default]
    Me,
    Opp,
}

impl Effect {
    /// Pure attack damage scalers / flags: always resolved before the damage (pass 0).
    pub fn is_scaler(&self) -> bool {
        matches!(
            self,
            Effect::Flip
                | Effect::NoWeakness
                | Effect::IgnoreWR
                | Effect::IgnoreResistance
                | Effect::IgnoreEffects
                | Effect::FailUnless { .. }
                | Effect::Optional { .. }
                | Effect::BonusDamage { .. }
                | Effect::PerSelfCounter { .. }
                | Effect::PerOppCounter { .. }
                | Effect::PerOppBench { .. }
                | Effect::PerOppHand { .. }
                | Effect::PerTypeEnergyAll { .. }
                | Effect::PerOppEnergyAll { .. }
                | Effect::PerDiscard { .. }
                | Effect::CoinDamage { .. }
                | Effect::CoinOrFail
                | Effect::PerEnergy { .. }
                | Effect::PerOppEnergy { .. }
                | Effect::PerBench { .. }
                | Effect::BonusIfDamaged { .. }
                | Effect::BonusIfOppEx { .. }
                | Effect::PerBenchBoth { .. }
                | Effect::PerEnergyBoth { .. }
                | Effect::CoinUntilTails { .. }
                | Effect::PerOppEx { .. }
                | Effect::PerOppPrizesTaken { .. }
                | Effect::PerMyBasic { .. }
                | Effect::PerInPlay { .. }
                | Effect::PerOppDiscard { .. }
                | Effect::PerBenchCounters { .. }
                | Effect::PerX { .. }
                | Effect::PerBenchWithEnergy { .. }
        ) || self.is_scaler_r5()
    }
    /// Round 5 scalers (one `matches!` per package so the packages append in disjoint places).
    #[inline]
    fn is_scaler_r5(&self) -> bool {
        // ---- R5 P1 ----
        // ---- R5 P2 ----
        // ---- R5 P3 ----
        // ---- R5 P4 ----
        // ---- R5 P5 ----
        false
    }
    /// Effects that produce the X register (counted picks); before a `PerX` they run in pass 0.
    pub fn sets_x(&self) -> bool {
        matches!(
            self,
            Effect::DiscardEnergy { .. } | Effect::MoveEnergy { .. } | Effect::DiscardFromHand { .. } | Effect::Search { .. } | Effect::Attach { .. } | Effect::DiscardStadium { .. } | Effect::HandToBottom { .. } | Effect::CoinCount { .. }
        ) || self.sets_x_r5()
    }
    /// Round 5 X producers (e.g. P1 `CountX`, P4 `PrizeFaceUp`).
    #[inline]
    fn sets_x_r5(&self) -> bool {
        // ---- R5 P1 ----
        if matches!(self, Effect::CountX { .. } | Effect::MillBoth { .. }) {
            return true;
        }
        // ---- R5 P2 ----
        // ---- R5 P3 ----
        // ---- R5 P4 ----
        if matches!(self, Effect::PrizeFaceUp { .. } | Effect::OppHandRandom { .. }) {
            return true;
        }
        // ---- R5 P5 ----
        // ---- FINAL B ----
        if matches!(self, Effect::RevealBottom { .. }) {
            return true;
        }
        false
    }
    // ---- FINAL A ----
    /// [Final A, F53 v2] an attack effect that may flip the attacking player's coins (Backtrack Badge offers a
    /// re-flip after such a batch)
    pub fn flips_coins(&self) -> bool {
        matches!(
            self,
            Effect::Flip
                | Effect::CoinDamage { .. }
                | Effect::CoinOrFail
                | Effect::CoinUntilTails { .. }
                | Effect::CoinCount { who: Side::Me, .. }
                | Effect::CoinStatus { .. }
                | Effect::CoinGust
                | Effect::CoinProtect
                | Effect::CoinDraw { .. }
                | Effect::Shield { coin: true, .. }
                | Effect::OppEnergyDiscard { coin: true, .. }
                | Effect::DamageEach { coin: true, .. }
        )
    }
    pub fn is_search(&self) -> bool {
        matches!(
            self,
            Effect::Search { .. } | Effect::SearchBasic { .. } | Effect::SearchBasicToBench { .. } | Effect::SearchPokemon { .. } | Effect::SearchEvolution { .. } | Effect::SearchEnergy { .. }
        )
    }
}

/// When an ability's effects run.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Deserialize)]
pub enum Trigger {
    /// once per turn, chosen by the player (the default)
    #[default]
    Activated,
    /// when played from hand onto the Bench
    OnBench,
    /// when played from hand to evolve
    OnEvolve,
    /// always on (Passive* effects)
    Passive,
    /// after an attack of the opponent damaged this Pokémon (`active_only`, `ko_only`) (F24)
    OnDamaged,
    /// once during my turn while this card is in my hand (Action::HandAbility, Talonflame ex)
    InHand,
    /// when this Pokémon moves from the Active Spot to the Bench during my turn (Palafin Zero to Hero)
    OnToBench,
    /// when this Pokémon moves from my Bench to the Active Spot during my turn (Yanmega ex Buzzing Boost)
    OnToActive,
    // ---- R5 P1 ----
    // ---- R5 P2 ----
    /// [P2, F38] during Pokémon Checkup, after the Special Conditions (in play only)
    OnCheckup,
    // ---- R5 P3 ----
    /// [P3] event triggers (F43), resolved through the trigger queue after the event's effect finishes:
    /// the opponent attaches an Energy card from their hand to 1 of their Pokémon
    OppAttachFromHand,
    /// I attach an Energy card from my hand to 1 of my Pokémon
    OwnAttachFromHand,
    /// the opponent plays a Pokémon from their hand to evolve 1 of their Pokémon
    OppEvolveFromHand,
    /// during the opponent's turn their Active Pokémon moves to the Bench
    OppActiveToBench,
    /// during my turn a Pokémon of mine matching the ability's `watch` moves from the Bench to the Active Spot
    AllyMovedUp,
    // ---- R5 P4 ----
    // ---- R5 P5 ----
    // ---- FINAL C ----
    /// during the opponent's turn this card is discarded from my deck by an effect of their attack, Ability,
    /// Item or Supporter (Ferrothorn Startling Drop; the card is in the discard pile, not in play)
    MilledByOpp,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Deserialize)]
pub enum Where {
    #[default]
    Any,
    Active,
    Bench,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Pokemon,
    Item,
    Supporter,
    Tool,
    Stadium,
    Energy,
}

/// What a trainer's targeted effect points at.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Target {
    None,
    OppBench,
    OppWithEnergy,
    OwnBench,
    OwnDamaged,
    OwnNoTool,
    OwnAny,
    OwnCandy,
    /// an opponent's Pokémon with a Tool or a Special Energy (Ruffian)
    OppToolOrSpecial,
    /// any of my Pokémon, if I have another one in play (Scoop Up Cyclone)
    OwnPokemon,
    /// my unevolved Basic Pokémon (Transformation Tome)
    OwnBasic,
    /// any of my Pokémon (Acerola's Mischief)
    OwnInPlay,
    /// my evolved Pokémon (Strange Timepiece; `target_filter` applies)
    OwnEvolved,
    // ---- R5 P1 ----
    // ---- R5 P2 ----
    // ---- R5 P3 ----
    // ---- R5 P4 ----
    // ---- R5 P5 ----
}

#[derive(Clone, Debug)]
pub struct AttackDef {
    pub name: String,
    pub cost: [u8; N_TYPES],
    pub cost_total: u8,
    pub damage: u16,
    pub effects: Vec<Effect>,
    /// card text not (fully) encoded yet
    pub todo: bool,
    /// bit i: effect i resolves before the damage (pass 0): scalers, flags, X-producing effects followed
    /// later by a `PerX`, and effects marked by `BeforeDamage`. An attack has at most 64 effects (load error).
    pub pass0: u64,
    /// "ignore all Energy in this attack's cost" while this holds (F20)
    pub free_if: Option<Cond>,
    // ---- R5 P1 ----
    /// [R5 P1] the cost is `cost_if.cost` while `cost_if.cond` holds (F32 §10)
    pub cost_if: Option<CostIf>,
    // ---- R5 P2 ----
    // ---- R5 P3 ----
    // ---- R5 P4 ----
    // ---- R5 P5 ----
}

/// Conditional energy provision (F21): replaces the card's normal provision while it holds.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ProvidesIf {
    pub holder: Option<CardFilter>,
    pub cond: Option<Cond>,
    /// the holder has another Special Energy attached
    pub other_special: bool,
    pub provides: [u8; N_TYPES],
    pub provides_total: u8,
    pub provides_any: u8,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawProvidesIf {
    #[serde(default)]
    holder: Option<CardFilter>,
    #[serde(default)]
    cond: Option<Cond>,
    #[serde(default)]
    other_special: bool,
    #[serde(default)]
    provides: Vec<EType>,
    #[serde(default)]
    provides_any: u8,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawFlex {
    n: u8,
    types: Vec<EType>,
}

/// "your opponent takes n fewer Prize cards" (Tools, Energy)
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PrizeReduce {
    pub n: u8,
    /// only if the holder matches
    #[serde(default)]
    pub holder: Option<CardFilter>,
    /// at most once per game for each player (Legacy Energy)
    #[serde(default)]
    pub once_per_game: bool,
}

#[derive(Clone, Debug)]
pub struct AbilityDef {
    pub name: String,
    pub effects: Vec<Effect>,
    pub trigger: Trigger,
    pub todo: bool,
    /// once-per-turn group shared across Pokémon ("can't use more than 1 X Ability each turn"); 0 = none
    pub group: u16,
    /// "as often as you like during your turn" (no per-Pokémon once-per-turn)
    pub unlimited: bool,
    /// OnBench / OnEvolve: "you may" (the player gets a YesNo); default true for those triggers
    pub optional: bool,
    /// OnDamaged: only if it was the Active when damaged (default true) / only if it is Knocked Out
    pub active_only: bool,
    pub ko_only: bool,
    /// [R5 P0] a second trigger (`"triggers": [a, b]`, F30 d): the ability fires on either
    pub trigger2: Option<Trigger>,
    // ---- R5 P1 ----
    // ---- R5 P2 ----
    /// [P2] "doesn't stack": several working copies count once (by name); without it every copy counts
    pub no_stack: bool,
    /// [P2, F37] OnDamaged: triggers when one of its owner's Pokémon matching `watch` is damaged (with
    /// `active_only`: that Pokémon was the Active), instead of only this Pokémon
    pub watch: Option<CardFilter>,
    // ---- R5 P3 ----
    /// [P3] AllyMovedUp: the Pokémon whose move fires the trigger (F43); `FRef::NONE` = any (JSON `watch_moved`)
    pub watch_moved: FRef,
    /// [P3] event triggers (F43): only while this Pokémon is the Active (JSON `"active_only": true`)
    pub ev_active_only: bool,
    // ---- R5 P4 ----  (no_stack: shared with P2 above)
    // ---- R5 P5 ----
}

impl AbilityDef {
    /// Does this ability fire on trigger `t` (either of its triggers, F30 d)?
    #[inline]
    pub fn has_trigger(&self, t: Trigger) -> bool {
        self.trigger == t || self.trigger2 == Some(t)
    }
}

/// [R5 P3] `Delayed.when` (F42)
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
pub enum DelayWhen {
    /// at the end of the opponent's next turn
    EndOfOppTurn,
    /// at the end of this turn
    EndOfThisTurn,
    /// at the start of my next turn
    MyNextTurn,
}

/// [R5 P3] `Delayed.on` (F42)
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Deserialize)]
pub enum DelayOn {
    /// keyed to the Defending Pokémon (dropped when it leaves the Active Spot or evolves)
    #[default]
    Defending,
    Player,
}

/// [R5 P3] `PassiveNoHeal.where` (F42)
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Deserialize)]
pub enum NoHealWhere {
    #[default]
    OppActive,
}

fn one_u8() -> u8 {
    1
}

/// Supporter on the first turn of the game.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum FirstTurn {
    #[default]
    No,
    Yes,
    /// only if I went first
    IfFirst,
}

impl<'de> Deserialize<'de> for FirstTurn {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        #[derive(Deserialize)]
        #[serde(untagged)]
        enum Raw {
            B(bool),
            S(String),
        }
        match Raw::deserialize(d)? {
            Raw::B(true) => Ok(FirstTurn::Yes),
            Raw::B(false) => Ok(FirstTurn::No),
            Raw::S(s) if s == "if_first" => Ok(FirstTurn::IfFirst),
            Raw::S(s) => Err(serde::de::Error::custom(format!("first_turn: {s}"))),
        }
    }
}

#[derive(Clone, Debug)]
pub struct CardDef {
    pub id: u16,
    /// unique key: the card's "id" from JSON if given (e.g. "sv8-57"), else its name
    pub key: String,
    pub name: String,
    pub name_id: u16,
    pub kind: Kind,
    pub tags: u16,
    pub owner: Owner,
    // pokemon
    pub stage: u8,
    pub from: u16, // name_id of pre-evolution, u16::MAX if none
    pub root: u16, // name_id of the Basic at the bottom of the line (for Rare Candy)
    pub hp: u16,
    pub ptype: EType,
    pub weakness: Option<EType>,
    pub resistance: Option<EType>,
    pub retreat: u8,
    pub prizes: u8,
    pub ex: bool,
    pub attacks: Vec<AttackDef>,
    pub ability: Option<AbilityDef>,
    // trainer
    pub effects: Vec<Effect>,
    pub target: Target,
    pub discard_cost: u8,
    pub first_turn_ok: FirstTurn,
    // energy
    pub provides: [u8; N_TYPES],
    pub provides_total: u8,
    /// units of "any type" energy
    pub provides_any: u8,
    /// provides 1 unit of any type while attached to a Basic Pokémon (Prism Energy)
    pub any_if_basic: bool,
    pub basic_energy: bool,
    pub on_attach: Vec<Effect>,
    /// on_attach is "you may" (the player gets a YesNo)
    pub on_attach_optional: bool,
    /// tools and special energy: when the holder is Active and damaged by an attack
    pub on_damaged: Vec<Effect>,
    pub todo: bool,
    /// encoded stronger than printed: the deck builder must not add it on its own
    pub stronger: bool,
    pub name32: Name32,
    pub ability32: Option<Name32>,
    /// name of the pre-evolution (Name32), for `evolves_from`
    pub from32: Name32,
    /// `abf::*` bits computed at load
    pub ab_flags: u8,
    /// trainer: which of my Pokémon may be targeted
    pub target_filter: Option<CardFilter>,
    pub target_max_left: Option<u16>,
    // ---- round 2 ----
    /// trainer "Choose 1:" modes (each its own effect list and target); empty = `effects`
    pub modes: Vec<Vec<Effect>>,
    pub mode_targets: Vec<Target>,
    /// stadium: once-per-turn action of the player whose turn it is
    pub action: Vec<Effect>,
    /// energy: the holder matching this can't be affected by Special Conditions
    pub status_immune: Option<CardFilter>,
    /// tool / energy: prize reduction when the holder is KO'd by attack damage
    pub prize_reduce: Option<PrizeReduce>,
    /// trainer target restrictions: only my Active / at least n energy cards / opponent's Benched matching
    pub target_active: bool,
    pub target_min_energy: u8,
    pub opp_target_filter: Option<CardFilter>,
    /// "You must play 2 <this card> at once"
    pub play_pair: bool,
    /// trainer: its effects cure Special Conditions (a target with a condition but no damage is legal)
    pub cures: bool,
    // ---- round 3 ----
    /// tool / special energy: its effects (tool effects, on_damaged, hp_bonus, prevent_effects) apply only while
    /// the holder matches
    pub holder: Option<CardFilter>,
    /// on_damaged triggers only while the holder is the Active (default true)
    pub on_damaged_active_only: bool,
    /// energy: the holder gets +hp_bonus HP
    pub hp_bonus: u16,
    /// energy: prevent all effects of the opponent's attacks done to the holder
    pub prevent_effects: bool,
    /// energy: conditional provision / flexible units (n of the types in the mask) / holder restriction
    pub provides_if: Option<ProvidesIf>,
    pub provides_flex: Option<(u16, u8)>,
    pub attach_only: Option<CardFilter>,
    /// energy: discarded at the end of its owner's turn if attached to one of its Pokémon (F23)
    pub end_turn_discard: bool,
    /// energy: discarded by an effect of its holder's attack -> re-attached after the attack
    pub boomerang: bool,
    /// energy: the holder's attacks do this much less damage to the opponent's Pokémon (before W/R)
    pub damage_minus: u16,
    /// tool: effects run at the end of its owner's turn (F23)
    pub end_turn: Vec<Effect>,
    // ---- round 5: card fields; each package adds its own below its anchor (and in RawCard / from_json) ----
    // ---- R5 P1 ----
    // ---- R5 P2 ----
    /// [P2, F37] tool / energy `on_damaged`: only if the holder is Knocked Out by that damage
    pub on_damaged_ko_only: bool,
    /// [P2, F37] tool / energy `on_damaged`: only for an Attacking Pokémon matching this
    pub on_damaged_attacker: Option<CardFilter>,
    // ---- R5 P3 ----
    /// [P3] tool: the Pokémon that may use this Tool's `attacks` (JSON `user`; F47 Tool attacks)
    pub tool_user: Option<CardFilter>,
    /// [P3] stadium: may be played during the same turn as a Stadium with this name (Ange Floette, F47)
    pub stadium_after: Option<u16>,
    // ---- R5 P4 ----
    /// "This card can't be put into your hand or deck from the discard pile" (GAP-B, Neutralization Zone)
    pub no_recover: bool,
    // ---- R5 P5 ----
    /// [P5] F48: an Item played as a Pokémon (`play_as`): the id of its Pokémon twin (`NONE_ID` = none). In
    /// play the slot holds the twin; in every zone the card is the Item.
    pub play_as: u16,
    /// [P5] F48: the twin's Item (`NONE_ID` = not a twin)
    pub twin_of: u16,
    /// [P5] F48: this Pokémon can't be affected by any Special Conditions (a fossil twin)
    pub no_status: bool,
    /// [P5] energy: discarded by an effect of its holder's attack -> into the hand (`"boomerang": "Hand"`,
    /// F52 Nitro Fire Energy; only while the holder matches `holder`)
    pub boomerang_hand: bool,
    /// [P5] F54: an Item / Supporter whose effects (or modes) have an op the public-zone legality rule checks
    pub rule_ops: bool,
}


/// [R5 P5] "no card" for the card-id fields `play_as` / `twin_of`
pub const NONE_ID: u16 = u16::MAX;
/// [R5 P5] Retreat Cost of a Pokémon that can't retreat (a fossil twin, `play_as.no_retreat`)
pub const NO_RETREAT: u8 = 255;

/// [R5 P5] F48 `play_as`: the twin Pokémon card (any Pokémon card field; `name` / `kind` come from the Item)
struct PlayAs {
    card: Box<RawCard>,
    status_immune: bool,
}

/// `"play_as": {"hp": 60, "type": "Colorless", "no_retreat": true, "status_immune": true, "ability": {…}}`
fn de_play_as<'de, D: Deserializer<'de>>(d: D) -> Result<Option<PlayAs>, D::Error> {
    use serde::de::Error;
    let mut v = serde_json::Value::deserialize(d)?;
    let m = v.as_object_mut().ok_or_else(|| D::Error::custom("play_as: an object"))?;
    let flag = |m: &mut serde_json::Map<String, serde_json::Value>, k: &str| -> Result<bool, D::Error> {
        match m.remove(k) {
            None => Ok(false),
            Some(serde_json::Value::Bool(b)) => Ok(b),
            Some(x) => Err(D::Error::custom(format!("play_as: {k}: a bool, not {x}"))),
        }
    };
    let no_retreat = flag(m, "no_retreat")?;
    let status_immune = flag(m, "status_immune")?;
    for k in ["name", "kind", "id", "play_as"] {
        if m.contains_key(k) {
            return Err(D::Error::custom(format!("play_as: {k} is taken from the Item")));
        }
    }
    m.insert("name".into(), "".into());
    m.insert("kind".into(), "Pokemon".into());
    let mut card = RawCard::deserialize(v).map_err(|e| D::Error::custom(format!("play_as: {e}")))?;
    if no_retreat {
        card.retreat = NO_RETREAT;
    }
    Ok(Some(PlayAs { card: Box::new(card), status_immune }))
}

/// `"boomerang"`: true (re-attached after the attack, F23) = 1 | "Hand" (into the hand, R5 P5) = 2
fn de_boomerang<'de, D: Deserializer<'de>>(d: D) -> Result<u8, D::Error> {
    match serde_json::Value::deserialize(d)? {
        serde_json::Value::Bool(b) => Ok(b as u8),
        serde_json::Value::String(s) if s == "Hand" => Ok(2),
        x => Err(serde::de::Error::custom(format!("boomerang: true | false | \"Hand\", not {x}"))),
    }
}

impl Effect {
    /// [R5 P5] Ops of a Trainer that act on a public zone (my discard pile, the Pokémon in play, the Stadium) and
    /// can have nothing to act on there: the F54 legality rule (`Game::trainer_playable`) checks them.
    pub fn public_rule_op(&self) -> bool {
        matches!(
            self,
            Effect::Search { from: Src::Discard, .. }
                | Effect::Search { dest: Dst::Bench, .. }
                | Effect::RecoverEnergy { .. }
                | Effect::RecoverPokemon { .. }
                | Effect::BenchFromDiscard { .. }
                | Effect::SwapFromDiscard { .. }
                | Effect::Attach { .. }
                | Effect::AccelFromDiscard { .. }
                | Effect::Heal { target: EffTarget::Choose, .. }
                | Effect::HealAll { .. }
                | Effect::DiscardTools { .. }
                | Effect::MoveEnergy { .. }
                | Effect::DiscardEnergy { .. }
                | Effect::GustChoose
                | Effect::SwitchOwn { .. }
                | Effect::OppSwitchOut
                | Effect::DiscardStadium { .. }
        )
    }
}

impl CardDef {
    #[inline]
    pub fn is_pokemon(&self) -> bool {
        self.kind == Kind::Pokemon
    }
    #[inline]
    pub fn is_basic(&self) -> bool {
        self.kind == Kind::Pokemon && self.stage == 0
    }
    #[inline]
    pub fn is_trainer(&self) -> bool {
        matches!(self.kind, Kind::Item | Kind::Supporter | Kind::Tool | Kind::Stadium)
    }
    #[inline]
    pub fn has(&self, t: u16) -> bool {
        self.tags & t != 0
    }
    /// May the deck builder add this card on its own? Not if any of its text is
    /// still uncoded (todo) or its encoding is stronger than the printed card.
    #[inline]
    pub fn searchable(&self) -> bool {
        !self.stronger && !self.todo && !self.attacks.iter().any(|a| a.todo) && !self.ability.as_ref().map_or(false, |a| a.todo)
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawAttack {
    name: String,
    #[serde(default)]
    cost: Vec<EType>,
    #[serde(default)]
    damage: u16,
    #[serde(default)]
    effects: Vec<Effect>,
    #[serde(default)]
    todo: bool,
    #[serde(default)]
    #[allow(dead_code)]
    text: Option<String>,
    #[serde(default)]
    free_if: Option<Cond>,
    // ---- R5 P1 ----
    #[serde(default)]
    cost_if: Option<CostIf>,
    // ---- R5 P2 ----
    // ---- R5 P3 ----
    // ---- R5 P4 ----
    // ---- R5 P5 ----
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawAbility {
    name: String,
    #[serde(default)]
    trigger: Option<Trigger>,
    /// [R5 P0] one or two triggers (F30 d), instead of `trigger`
    #[serde(default)]
    triggers: Vec<Trigger>,
    #[serde(default)]
    effects: Vec<Effect>,
    #[serde(default)]
    todo: bool,
    #[serde(default)]
    #[allow(dead_code)]
    text: Option<String>,
    /// "name" (1 per turn across all abilities with this name) | "unlimited"
    #[serde(default)]
    limit: Option<String>,
    /// 1 per turn across all abilities whose name contains this text
    #[serde(default)]
    limit_group: Option<String>,
    #[serde(default)]
    optional: Option<bool>,
    #[serde(default)]
    active_only: Option<bool>,
    #[serde(default)]
    ko_only: bool,
    // ---- R5 P1 ----
    // ---- R5 P2 ----
    #[serde(default)]
    no_stack: bool,
    #[serde(default)]
    watch: Option<CardFilter>,
    // ---- R5 P3 ----
    #[serde(default)]
    watch_moved: FRef,
    // ---- R5 P4 ----
    // ---- R5 P5 ----
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawCard {
    #[serde(default)]
    id: Option<String>,
    name: String,
    kind: String,
    #[serde(default)]
    tags: Vec<String>,
    #[serde(default)]
    stage: u8,
    #[serde(default)]
    from: Option<String>,
    #[serde(default)]
    hp: u16,
    #[serde(rename = "type", default)]
    ptype: Option<EType>,
    #[serde(default)]
    weakness: Option<EType>,
    #[serde(default)]
    resistance: Option<EType>,
    #[serde(default)]
    retreat: u8,
    #[serde(default)]
    ex: bool,
    #[serde(default)]
    prizes: Option<u8>,
    #[serde(default)]
    attacks: Vec<RawAttack>,
    #[serde(default)]
    ability: Option<RawAbility>,
    #[serde(default)]
    effects: Vec<Effect>,
    #[serde(default)]
    discard: u8,
    #[serde(default)]
    first_turn: FirstTurn,
    #[serde(default)]
    provides: Vec<EType>,
    #[serde(default)]
    provides_any: u8,
    #[serde(default)]
    any_if_basic: bool,
    #[serde(default)]
    basic: bool,
    #[serde(default)]
    on_attach: Vec<Effect>,
    /// on_attach is optional ("you may")
    #[serde(default)]
    optional: bool,
    #[serde(default)]
    on_damaged: Vec<Effect>,
    #[serde(default)]
    todo: bool,
    #[serde(default)]
    #[allow(dead_code)]
    text: Option<String>,
    #[serde(default)]
    printings: Vec<String>,
    #[serde(default)]
    stronger: bool,
    #[serde(default)]
    target_filter: Option<CardFilter>,
    #[serde(default)]
    target_max_left: Option<u16>,
    #[serde(default)]
    modes: Vec<Vec<Effect>>,
    #[serde(default)]
    action: Vec<Effect>,
    #[serde(default)]
    status_immune: Option<CardFilter>,
    #[serde(default)]
    prize_reduce: Option<PrizeReduce>,
    /// "Active": only my Active Pokémon may be the target
    #[serde(default)]
    target_where: Option<String>,
    #[serde(default)]
    target_min_energy: u8,
    #[serde(default)]
    opp_target_filter: Option<CardFilter>,
    #[serde(default)]
    play_pair: bool,
    #[serde(default)]
    holder: Option<CardFilter>,
    #[serde(default)]
    active_only: Option<bool>,
    #[serde(default)]
    hp_bonus: u16,
    #[serde(default)]
    prevent_effects: bool,
    #[serde(default)]
    provides_if: Option<RawProvidesIf>,
    #[serde(default)]
    provides_flex: Option<RawFlex>,
    #[serde(default)]
    attach_only: Option<CardFilter>,
    #[serde(default)]
    end_turn_discard: bool,
    #[serde(default, deserialize_with = "de_boomerang")]
    boomerang: u8,
    #[serde(default)]
    damage_minus: u16,
    #[serde(default)]
    end_turn: Vec<Effect>,
    // ---- round 5 ----
    // ---- R5 P1 ----
    // ---- R5 P2 ----
    #[serde(default)]
    ko_only: bool,
    #[serde(default)]
    attacker: Option<CardFilter>,
    // ---- R5 P3 ----
    #[serde(default)]
    user: Option<CardFilter>,
    #[serde(default)]
    stadium_after: Option<String>,
    // ---- R5 P4 ----
    #[serde(default)]
    no_recover: bool,
    // ---- R5 P5 ----
    /// F48: this Item is played as a Pokémon (its twin card)
    #[serde(default, deserialize_with = "de_play_as")]
    play_as: Option<PlayAs>,
}

/// Pool-level feature flags (F18-F24): per-step checks are skipped when no card needs them.
#[derive(Clone, Copy, Debug, Default)]
pub struct Feat {
    /// effect immunity / shields (fx_blocked)
    pub fx_shield: bool,
    /// HP modifiers beyond tools and stadiums (PassiveHp, energy hp_bonus)
    pub hp_mod: bool,
    /// attack cost modifiers
    pub cost_mod: bool,
    /// retreat cost modifiers
    pub retreat_mod: bool,
    /// on-damaged triggers (tool / energy on_damaged, OnDamaged abilities, RetaliateNext)
    pub on_damaged: bool,
    /// end-of-turn effects (tool end_turn, energy end_turn_discard)
    pub end_turn: bool,
    /// energy provision depending on the holder (provides_if / flex / attach_only / PassiveEnergyBoost)
    pub energy_mod: bool,
    /// energy provision depending on the whole game (PassiveEnergyBoost, provides_if.cond)
    pub energy_global: bool,
    pub survive: bool,
    pub attack_twice: bool,
    pub boomerang: bool,
    pub no_bench_counters: bool,
    // ---- round 4 ----
    /// a Stadium changes the Bench size (F27)
    pub bench_size: bool,
    /// evolution rule changes (EvolveAnytime, PassiveEvolveEarly, PassiveEvolvesInto, devolving)
    pub evolve_mod: bool,
    /// Memory Helix (PassiveUseBenchAttacks)
    pub bench_attacks: bool,
    /// abilities usable from hand
    pub hand_ability: bool,
    /// abilities triggered by moving between the Active Spot and the Bench
    pub to_bench: bool,
    // ---- round 5 (FEATURES_R5 §8); each package computes its flags below its anchor in `Pool::from_json` ----
    /// [P0] some filter has an in-play part (`SRef`, F31)
    pub xfilter: bool,
    /// [P0] some Special Energy card has `effects` (Tool vocabulary, F41)
    pub energy_effects: bool,
    /// [P1] Count expressions beyond Const / X
    pub counts: bool,
    /// [P2] damage modifiers / damage memory / Checkup modifiers / `no_stack` dedupe
    pub dmg_mod: bool,
    pub dmg_memory: bool,
    pub checkup_mod: bool,
    pub stack_dedup: bool,
    /// [P3] delayed effects, locks, event triggers, retreat modifiers, Tool attacks
    pub delayed: bool,
    pub locks2: bool,
    pub triggers2: bool,
    pub retreat2: bool,
    pub tool_attacks: bool,
    /// [P4] Prize modifiers, opponent-side actions, hidden-information ops
    pub prize_mod: bool,
    pub opp_actions: bool,
    pub info_ops: bool,
    /// [P5] Antique Fossils (Items played as Pokémon)
    pub fossils: bool,
    // ---- R5 P1 ----
    /// [P1] some card has `PassiveOppCost` (GAP-A): `attack_cost_of` scans the opponent's passives
    pub opp_cost: bool,
    // ---- R5 P2 ----
    /// PassiveTypes (type changes read by W/R and type filters)
    pub ptypes: bool,
    /// ToolReflip (F53)
    pub reflip: bool,
    /// a filter with `has_ability` is matched live (an Ability switched off doesn't count)
    pub live_ability: bool,
    /// PassiveHpAll (HP of other Pokémon: `hp` scans the holder's side)
    pub hp_all: bool,
    /// an OnDamaged ability with `watch` (resolve_pend scans the owner's Pokémon)
    pub watch: bool,
    // ---- R5 P3 ----
    // ---- R5 P4 ----
    /// [P4] some card has PassiveNoReturnToHand (Milotic) / `no_recover` (Neutralization Zone)
    pub no_return: bool,
    pub no_recover: bool,
    // ---- R5 P5 ----
    /// [P5] some Item / Supporter has an op the public-zone legality rule checks (F54)
    pub trainer_rule: bool,
    /// [P5] ToolStatusImmune (F52)
    pub tool_status: bool,
    /// [P5] Energy `"boomerang": "Hand"` (F52)
    pub boomerang_hand: bool,
    /// [P5] a Special Energy with `on_attach` can be attached from hand by an effect (F51 rule fix)
    pub hand_on_attach: bool,
    /// [P5] some PassivePreventEffects has `all_mine` (F52)
    pub fx_all_mine: bool,
    /// [P5] F48: the fossil twins are the cards with ids >= this (they are appended last; valid when `fossils`)
    pub first_twin: u16,
    // ---- FINAL C ----
    /// [FINAL C] PassiveToolSlots (Multi Adapter): a Pokémon may hold 2 Tools (`Slot.tool2`)
    pub multi_tool: bool,
    /// [FINAL C] an ability with the MilledByOpp trigger (Ferrothorn): deck mills by the turn player emit events
    pub milled: bool,
    /// [FINAL C] an OnCheckup ability (Snorlax Good Sleep)
    pub on_checkup: bool,
    /// [FINAL C] a PassiveKoTo with `optional` (Huntail)
    pub koto_opt: bool,
    // ---- FINAL A ----
    /// [Final A] a Stadium HealMult (Legendary Trench)
    pub heal_mult: bool,
    /// [Final A] DefenderKoPrizeNext (Ribombee)
    pub def_ko_prize: bool,
    /// [Final A] `Status{Confused, counters}` (Lanturn: the Confusion self-damage amount)
    pub conf_n: bool,
}

impl Feat {
    /// [R5 P5] Is card `c` a fossil twin (F48)? No card lookup.
    #[inline]
    pub fn is_twin(&self, c: u16) -> bool {
        self.fossils && c >= self.first_twin && c != u16::MAX
    }
}

pub struct Pool {
    pub cards: Vec<CardDef>,
    /// key -> card, and name -> card when the name is unambiguous
    pub by_name: HashMap<String, u16>,
    /// name -> name_id (cards with the same name share it: copy limit + evolution)
    pub names: HashMap<String, u16>,
    pub ambiguous: std::collections::HashSet<String>,
    /// some card has a PassiveWeakness ability (else the scan is skipped)
    pub any_passive_weakness: bool,
    /// some card has a CantAttackUnless ability
    pub any_cant_attack_unless: bool,
    /// out-of-line filters (`FRef`)
    pub filters: Vec<CardFilter>,
    /// some card makes Pokémon immune to Special Conditions (stadium / energy / passive)
    pub any_status_immune: bool,
    /// some card has a PassiveAbilityLock
    pub any_ability_lock: bool,
    /// some card has a PassiveOppCantPlay
    pub any_play_lock: bool,
    /// some card has a PassiveNoCounterMove
    pub any_no_counter_move: bool,
    /// round-3 feature flags
    pub feat: Feat,
    // ---- round 5 ----
    /// [P0] out-of-line in-play filter parts (`SRef`, F31)
    pub xfilters: Vec<XFilter>,
    /// [P0] operand lists of `Count::Sum` (`CRef`, F32)
    pub count_lists: Vec<Vec<Count>>,
    /// [perf] `line_from[n]`: some card has `from == n` (an evolution line continues from name id n)
    pub line_from: Vec<bool>,
    /// [perf] per card: `pf::*` bits about its Passive ability (cached at load; read by hot engine checks)
    pub pflags: Vec<u32>,
    // ---- R5 P1 ----
    // ---- R5 P2 ----
    // ---- R5 P3 ----
    // ---- R5 P4 ----
    // ---- R5 P5 ----
}

/// [perf] Cached facts about a card's ability (`Pool.pflags`). A bit is set iff the card has an ability with the
/// Passive trigger whose effect list holds that effect (so a check that only acts on that effect can skip the
/// card when the bit is clear: same result, no `passive_on` work).
pub mod pf {
    use super::{CardDef, Effect, Trigger};
    /// a Passive ability at all
    pub const PASSIVE: u32 = 1;
    /// PassiveAbilityLock
    pub const ABILITY_LOCK: u32 = 2;
    /// PassiveHp
    pub const HP: u32 = 4;
    /// PassiveHpAll, or `no_stack` (it takes part in the no-stack bookkeeping of `Game::hp`)
    pub const HP_ALL: u32 = 8;
    /// CostSet / CostLess
    pub const COST: u32 = 16;
    /// PassiveOppCost
    pub const OPP_COST: u32 = 32;
    /// PassivePreventEffectsAll
    pub const PREVENT_ALL: u32 = 64;
    /// PassivePreventEffects
    pub const PREVENT: u32 = 128;
    /// PassiveFirstTurnAttack
    pub const FIRST_TURN_ATTACK: u32 = 256;
    /// PassiveUseBenchAttacks / PassiveUsePrevEvoAttacks
    pub const BENCH_ATTACKS: u32 = 512;
    /// PassiveEvolvesInto / PassiveEvolveEarly
    pub const EVOLVE: u32 = 1024;
    /// CantAttackUnless
    pub const CANT_ATTACK: u32 = 2048;
    /// PassiveOppCantPlay
    pub const OPP_CANT_PLAY: u32 = 4096;
    /// PassiveNoRetreatBasic
    pub const NO_RETREAT_BASIC: u32 = 8192;
    /// PassiveEnergyBoost
    pub const ENERGY_BOOST: u32 = 16384;
    /// PassiveCheckupCounters / CheckupExtra without a status
    pub const CHECKUP_CTR: u32 = 1 << 15;
    /// CheckupExtra with a status, or `no_stack` (the no-stack bookkeeping of `checkup_status_extra`)
    pub const CHECKUP_ST: u32 = 1 << 16;

    pub fn of(d: &CardDef) -> u32 {
        let Some(ab) = &d.ability else { return 0 };
        if !ab.has_trigger(Trigger::Passive) {
            return 0;
        }
        let mut f = PASSIVE;
        if ab.no_stack {
            f |= HP_ALL | CHECKUP_ST;
        }
        for e in &ab.effects {
            f |= match e {
                Effect::PassiveAbilityLock { .. } => ABILITY_LOCK,
                Effect::PassiveHp { .. } => HP,
                Effect::PassiveHpAll { .. } => HP_ALL,
                Effect::CostSet { .. } | Effect::CostLess { .. } => COST,
                Effect::PassiveOppCost { .. } => OPP_COST,
                Effect::PassivePreventEffectsAll { .. } => PREVENT_ALL,
                Effect::PassivePreventEffects { .. } => PREVENT,
                Effect::PassiveFirstTurnAttack => FIRST_TURN_ATTACK,
                Effect::PassiveUseBenchAttacks { .. } | Effect::PassiveUsePrevEvoAttacks => BENCH_ATTACKS,
                Effect::PassiveEvolvesInto { .. } | Effect::PassiveEvolveEarly => EVOLVE,
                Effect::CantAttackUnless { .. } => CANT_ATTACK,
                Effect::PassiveOppCantPlay { .. } => OPP_CANT_PLAY,
                Effect::PassiveNoRetreatBasic => NO_RETREAT_BASIC,
                Effect::PassiveEnergyBoost { .. } => ENERGY_BOOST,
                Effect::PassiveCheckupCounters { .. } | Effect::CheckupExtra { status: None, .. } => CHECKUP_CTR,
                Effect::CheckupExtra { status: Some(_), .. } => CHECKUP_ST,
                _ => 0,
            };
        }
        f
    }
}

fn count_types(v: &[EType]) -> [u8; N_TYPES] {
    let mut c = [0u8; N_TYPES];
    for t in v {
        c[*t as usize] += 1;
    }
    c
}

fn infer_target(kind: Kind, effects: &[Effect]) -> Target {
    if kind == Kind::Tool {
        return Target::OwnNoTool;
    }
    for e in effects {
        let t = match e {
            Effect::Gust | Effect::GustAndSwitch | Effect::CoinGust => Target::OppBench,
            Effect::OppEnergyDiscard { .. } => Target::OppWithEnergy,
            Effect::Switch => Target::OwnBench,
            Effect::Heal { target: EffTarget::Target, .. } | Effect::HealFull => Target::OwnDamaged,
            Effect::MoveBasicEnergy => Target::OwnAny,
            Effect::RareCandy => Target::OwnCandy,
            Effect::DiscardTargetTool => Target::OppToolOrSpecial,
            Effect::ToHand => Target::OwnPokemon,
            Effect::SwapFromDiscard { .. } => Target::OwnBasic,
            Effect::ShieldTarget { .. } => Target::OwnInPlay,
            Effect::Devolve { side: Side::Me, target: DevolveTarget::Target, .. } => Target::OwnEvolved,
            // ---- R5 P1 ----
            // ---- R5 P2 ----
            // ---- R5 P3 ----
            // ---- R5 P4 ----
            // ---- R5 P5 ----
            _ => continue,
        };
        return t;
    }
    Target::None
}

fn clear_parse_tables() {
    FILTERS.with(|t| t.borrow_mut().clear());
    XFILTERS.with(|t| t.borrow_mut().clear());
    COUNT_LISTS.with(|t| t.borrow_mut().clear());
    PENDING.with(|t| t.borrow_mut().clear());
}

/// Strict loading (F55): find the first card of `text` that fails to load and say where — the card, the
/// attack / ability, the op (`op` / `c` / `k` tag) and the unknown or wrong field. None if `text` isn't
/// a JSON list of objects.
fn locate_error(text: &str) -> Option<String> {
    let list: Vec<serde_json::Value> = serde_json::from_str(text).ok()?;
    for v in list {
        clear_parse_tables();
        let res = RawCard::deserialize(v.clone());
        let pending = PENDING.with(|t| std::mem::take(&mut *t.borrow_mut()));
        let name = v.get("name").and_then(|x| x.as_str()).unwrap_or("?");
        let card = match v.get("id").and_then(|x| x.as_str()) {
            Some(id) => format!("{name} [{id}]"),
            None => name.to_string(),
        };
        let msg = match res {
            Err(e) => e.to_string(),
            Ok(_) if !pending.is_empty() => format!("uses {} (not implemented yet)", pending[0]),
            Ok(_) => continue,
        };
        clear_parse_tables();
        // the unknown field, if the message names one
        let field = msg.split("unknown field `").nth(1).and_then(|r| r.split('`').next()).map(str::to_string);
        let mut path = Vec::new();
        let at = match &field {
            Some(f) => find_field(&v, f, &mut path).then(|| path.join(" > ")),
            None => None,
        };
        return Some(match at {
            Some(at) if !at.is_empty() => format!("cards json: card {card}: {at}: {msg}"),
            _ => format!("cards json: card {card}: {msg}"),
        });
    }
    clear_parse_tables();
    None
}

/// Depth-first search for the innermost object holding key `f`; `path` gets the attack / ability and op names.
fn find_field(v: &serde_json::Value, f: &str, path: &mut Vec<String>) -> bool {
    match v {
        serde_json::Value::Object(m) => {
            let label = ["op", "c", "k"].iter().find_map(|t| m.get(*t).and_then(|x| x.as_str()).map(|x| format!("{t} {x}")));
            let pushed = label.is_some();
            if let Some(l) = label {
                path.push(l);
            }
            for (k, x) in m {
                if let ("attacks", serde_json::Value::Array(a)) = (k.as_str(), x) {
                    for at in a {
                        path.push(format!("attack \"{}\"", at.get("name").and_then(|n| n.as_str()).unwrap_or("?")));
                        if find_field(at, f, path) {
                            return true;
                        }
                        path.pop();
                    }
                    continue;
                }
                if k == "ability" {
                    path.push(format!("ability \"{}\"", x.get("name").and_then(|n| n.as_str()).unwrap_or("?")));
                    if find_field(x, f, path) {
                        return true;
                    }
                    path.pop();
                    continue;
                }
                if find_field(x, f, path) {
                    return true;
                }
            }
            if m.contains_key(f) {
                return true;
            }
            if pushed {
                path.pop();
            }
            false
        }
        serde_json::Value::Array(a) => a.iter().any(|x| find_field(x, f, path)),
        _ => false,
    }
}

impl Pool {
    pub fn load(path: &str) -> Result<Pool, String> {
        let text = std::fs::read_to_string(path).map_err(|e| format!("{path}: {e}"))?;
        Pool::from_json(&text)
    }

    pub fn from_json(text: &str) -> Result<Pool, String> {
        clear_parse_tables();
        let raw: Result<Vec<RawCard>, _> = serde_json::from_str(text);
        let pending = PENDING.with(|t| std::mem::take(&mut *t.borrow_mut()));
        let raw = match raw {
            Ok(r) if pending.is_empty() => r,
            Ok(_) => return Err(locate_error(text).unwrap_or_else(|| format!("cards json: uses {} (not implemented yet)", pending[0]))),
            Err(e) => return Err(locate_error(text).unwrap_or_else(|| format!("cards json: {e}"))),
        };
        let filters = FILTERS.with(|t| std::mem::take(&mut *t.borrow_mut()));
        let xfilters = XFILTERS.with(|t| std::mem::take(&mut *t.borrow_mut()));
        let count_lists = COUNT_LISTS.with(|t| std::mem::take(&mut *t.borrow_mut()));
        let mut by_name = HashMap::new();
        let mut names: HashMap<String, u16> = HashMap::new();
        let mut ambiguous = std::collections::HashSet::new();
        for (i, r) in raw.iter().enumerate() {
            let key = r.id.clone().unwrap_or_else(|| r.name.clone());
            if by_name.insert(key.clone(), i as u16).is_some() {
                return Err(format!("duplicate card key {key} (give same-name versions distinct \"id\"s)"));
            }
            for p in &r.printings {
                by_name.entry(p.clone()).or_insert(i as u16);
            }
            if names.contains_key(&r.name) {
                ambiguous.insert(r.name.clone());
            } else {
                names.insert(r.name.clone(), i as u16);
            }
        }
        for (name, &first) in &names {
            if !ambiguous.contains(name) {
                by_name.entry(name.clone()).or_insert(first);
            }
        }
        // ---- R5 P5 (F48): each `play_as` Item gets a Pokémon twin, appended after every card (so card ids and
        // names stay as they are) and converted like any card; its name (and name id) is the Item's.
        let mut raw = raw;
        let mut twins: Vec<(usize, usize, bool)> = Vec::new();
        for i in 0..raw.len() {
            if let Some(pa) = raw[i].play_as.take() {
                if raw[i].kind != "Item" || !raw[i].effects.is_empty() || !raw[i].modes.is_empty() {
                    return Err(format!("{}: play_as: only an Item without effects / modes", raw[i].name));
                }
                raw[i].effects = vec![Effect::PlayAsPokemon];
                let mut t = *pa.card;
                t.name = raw[i].name.clone();
                t.id = Some(format!("{}#pokemon", raw[i].id.clone().unwrap_or_else(|| raw[i].name.clone())));
                twins.push((i, raw.len(), pa.status_immune));
                raw.push(t);
            }
        }
        let mut cards = Vec::with_capacity(raw.len());
        let mut name_limits: Vec<String> = Vec::new();
        let mut group_limits: Vec<String> = Vec::new();
        for (i, r) in raw.into_iter().enumerate() {
            let err = |m: String| format!("{}: {m}", r.name);
            let kind = match r.kind.as_str() {
                "Pokemon" => Kind::Pokemon,
                "Item" => Kind::Item,
                "Supporter" => Kind::Supporter,
                "Tool" => Kind::Tool,
                "Stadium" => Kind::Stadium,
                "Energy" => Kind::Energy,
                k => return Err(err(format!("unknown kind {k}"))),
            };
            let mut tags = tag_bits(&r.tags).map_err(err)?;
            if r.ex {
                tags |= tag::EX | tag::RULE_BOX;
            }
            let from = match &r.from {
                Some(f) => *names.get(f).ok_or_else(|| err(format!("unknown pre-evolution {f}")))?,
                None => u16::MAX,
            };
            if kind == Kind::Pokemon && r.stage > 0 && from == u16::MAX {
                return Err(err(format!("stage {} needs \"from\"", r.stage)));
            }
            let mut attacks = Vec::new();
            for a in r.attacks {
                let cost = count_types(&a.cost);
                // the skip mask / pass-0 bits are u64 (F30 b)
                if a.effects.len() > 64 {
                    return Err(err(format!("attack {}: has {} effects (an attack has more than 64 effects; at most 64)", a.name, a.effects.len())));
                }
                // pass 0: scalers / flags, and X-producing effects that a later PerX reads
                let mut pass0 = 0u64;
                for (i, e) in a.effects.iter().enumerate() {
                    if e.is_scaler() || (e.sets_x() && a.effects[i + 1..].iter().any(|x| matches!(x, Effect::PerX { .. }))) {
                        pass0 |= 1 << i;
                    }
                }
                for (i, e) in a.effects.iter().enumerate() {
                    match *e {
                        Effect::ToTarget { .. } | Effect::CopyAttack { .. } => pass0 |= 1 << i,
                        // "before doing damage" (F30 a): the marker and the next n effects resolve in pass 0
                        Effect::BeforeDamage { n } => {
                            for k in i..=(i + n as usize).min(a.effects.len() - 1) {
                                pass0 |= 1 << k;
                            }
                        }
                        _ => {}
                    }
                }
                attacks.push(AttackDef {
                    name: a.name,
                    cost,
                    cost_total: a.cost.len() as u8,
                    damage: a.damage,
                    effects: a.effects,
                    todo: a.todo,
                    pass0,
                    free_if: a.free_if,
                    // ---- R5 P1 ----
                    cost_if: a.cost_if,
                    // ---- R5 P2 ----
                    // ---- R5 P3 ----
                    // ---- R5 P4 ----
                    // ---- R5 P5 ----
                });
            }
            if r.modes.len() > 8 {
                return Err(err("at most 8 modes".into()));
            }
            let target_active = match r.target_where.as_deref() {
                None | Some("Any") => false,
                Some("Active") => true,
                Some(w) => return Err(err(format!("target_where {w} (Active | Any)"))),
            };
            let prizes = r.prizes.unwrap_or(if tags & tag::MEGA != 0 {
                3
            } else if tags & tag::EX != 0 {
                2
            } else {
                1
            });
        let ability = match r.ability {
                Some(a) => {
                    let unlimited = match a.limit.as_deref() {
                        None => false,
                        Some("unlimited") => true,
                        Some("name") => {
                            name_limits.push(a.name.clone());
                            false
                        }
                        Some(l) => return Err(err(format!("ability limit {l} (name | unlimited)"))),
                    };
                    if let Some(gname) = &a.limit_group {
                        group_limits.push(gname.clone());
                    }
                    // one trigger (`trigger`) or two (`triggers`, F30 d)
                    let (trigger, trigger2) = match (a.trigger, a.triggers.as_slice()) {
                        (Some(_), [_, ..]) => return Err(err(format!("ability {}: give \"trigger\" or \"triggers\", not both", a.name))),
                        (t, []) => (t.unwrap_or_default(), None),
                        (None, [t]) => (*t, None),
                        (None, [t, u]) if t != u => (*t, Some(*u)),
                        _ => return Err(err(format!("ability {}: \"triggers\" takes 1 or 2 different triggers", a.name))),
                    };
                    let optional = a.optional.unwrap_or([Some(trigger), trigger2].iter().any(|t| matches!(t, Some(Trigger::OnBench | Trigger::OnEvolve))));
                    Some(AbilityDef {
                        name: a.name,
                        effects: a.effects,
                        trigger,
                        todo: a.todo,
                        group: 0,
                        unlimited,
                        optional,
                        active_only: a.active_only.unwrap_or(true),
                        ko_only: a.ko_only,
                        trigger2,
                        // ---- R5 P1 ----
                        // ---- R5 P2 ----
                        no_stack: a.no_stack,
                        watch: a.watch,
                        // ---- R5 P3 ----
                        watch_moved: a.watch_moved,
                        ev_active_only: a.active_only == Some(true),
                        // ---- R5 P4 ----
                        // ---- R5 P5 ----
                    })
                }
                None => None,
            };
            let provides = count_types(&r.provides);
            let provides_if = r.provides_if.map(|x| ProvidesIf {
                holder: x.holder,
                cond: x.cond,
                other_special: x.other_special,
                provides: count_types(&x.provides),
                provides_total: x.provides.len() as u8,
                provides_any: x.provides_any,
            });
            let provides_flex = r.provides_flex.map(|x| (x.types.iter().fold(0u16, |m, t| m | 1 << *t as u16), x.n));
            cards.push(CardDef {
                id: i as u16,
                name_id: names[&r.name],
                key: r.id.clone().unwrap_or_else(|| r.name.clone()),
                owner: Owner::of_name(&r.name),
                name: r.name,
                kind,
                tags,
                stage: r.stage,
                from,
                root: u16::MAX,
                hp: r.hp,
                ptype: r.ptype.unwrap_or(EType::Colorless),
                weakness: r.weakness,
                resistance: r.resistance,
                retreat: r.retreat,
                prizes,
                ex: tags & tag::EX != 0,
                attacks,
                ability,
                target: infer_target(kind, &r.effects),
                cures: r.effects.iter().chain(r.modes.iter().flatten()).any(|e| matches!(e, Effect::CureStatus | Effect::CureOne)),
                effects: r.effects,
                discard_cost: r.discard,
                first_turn_ok: r.first_turn,
                provides_total: r.provides.len() as u8,
                provides,
                provides_any: r.provides_any,
                any_if_basic: r.any_if_basic,
                basic_energy: kind == Kind::Energy && r.basic,
                on_attach: r.on_attach,
                on_attach_optional: r.optional,
                on_damaged: r.on_damaged,
                todo: r.todo,
                stronger: r.stronger,
                name32: Name32::default(),
                ability32: None,
                from32: r.from.as_deref().map(Name32::new).unwrap_or_default(),
                ab_flags: 0,
                target_filter: r.target_filter,
                target_max_left: r.target_max_left,
                mode_targets: r.modes.iter().map(|m| infer_target(kind, m)).collect(),
                modes: r.modes,
                action: r.action,
                status_immune: r.status_immune,
                prize_reduce: r.prize_reduce,
                target_active,
                target_min_energy: r.target_min_energy,
                opp_target_filter: r.opp_target_filter,
                play_pair: r.play_pair,
                holder: r.holder,
                on_damaged_active_only: r.active_only.unwrap_or(true),
                hp_bonus: r.hp_bonus,
                prevent_effects: r.prevent_effects,
                provides_if,
                provides_flex,
                attach_only: r.attach_only,
                end_turn_discard: r.end_turn_discard,
                boomerang: r.boomerang == 1,
                damage_minus: r.damage_minus,
                end_turn: r.end_turn,
                // ---- R5 P1 ----
                // ---- R5 P2 ----
                on_damaged_ko_only: r.ko_only,
                on_damaged_attacker: r.attacker,
                // ---- R5 P3 ----
                tool_user: r.user,
                stadium_after: match &r.stadium_after {
                    Some(n) => Some(*names.get(n).ok_or_else(|| format!("stadium_after: unknown card {n}"))?),
                    None => None,
                },
                // ---- R5 P4 ----
                no_recover: r.no_recover,
                // ---- R5 P5 ----
                play_as: NONE_ID,
                twin_of: NONE_ID,
                no_status: false,
                boomerang_hand: r.boomerang == 2,
                rule_ops: false,
            });
        }
        // once-per-turn groups (F02): "limit_group": X covers every ability whose name contains X;
        // "limit": "name" covers every ability with exactly that name. Ids are 1-based.
        let mut group_names: Vec<String> = Vec::new();
        for c in cards.iter_mut() {
            c.name32 = Name32::new(&c.name);
            c.ability32 = c.ability.as_ref().map(|a| Name32::new(&a.name));
            if let Some(a) = &mut c.ability {
                if a.effects.iter().any(|e| matches!(e, Effect::KnockOutSelf)) {
                    c.ab_flags |= abf::KOS_SELF;
                }
                let key = group_limits
                    .iter()
                    .find(|g| a.name.contains(g.as_str()))
                    .map(|g| format!("~{g}"))
                    .or_else(|| name_limits.iter().find(|n| **n == a.name).map(|n| format!("={n}")));
                if let Some(k) = key {
                    let id = match group_names.iter().position(|x| *x == k) {
                        Some(i) => i + 1,
                        None => {
                            group_names.push(k);
                            group_names.len()
                        }
                    };
                    a.group = id as u16;
                }
            }
        }
        let has_op = |f: &dyn Fn(&Effect) -> bool| cards.iter().any(|c| c.ability.as_ref().map_or(false, |a| a.effects.iter().any(|e| f(e))));
        let any_passive_weakness = has_op(&|e| matches!(e, Effect::PassiveWeakness { .. }));
        let any_cant_attack_unless = has_op(&|e| matches!(e, Effect::CantAttackUnless { .. }));
        let any_ability_lock = has_op(&|e| matches!(e, Effect::PassiveAbilityLock { .. }));
        let any_play_lock = has_op(&|e| matches!(e, Effect::PassiveOppCantPlay { .. }));
        let any_no_counter_move = has_op(&|e| matches!(e, Effect::PassiveNoCounterMove));
        let any_status_immune = has_op(&|e| matches!(e, Effect::PassiveStatusImmune { .. }))
            || cards.iter().any(|c| c.status_immune.is_some() || c.effects.iter().any(|e| matches!(e, Effect::NoStatus { .. })));
        let any_eff = |f: &dyn Fn(&Effect) -> bool| {
            cards.iter().any(|c| {
                c.effects.iter().chain(c.end_turn.iter()).chain(c.on_damaged.iter()).chain(c.modes.iter().flatten()).any(f)
                    || c.ability.as_ref().map_or(false, |a| a.effects.iter().any(f))
                    || c.attacks.iter().any(|a| a.effects.iter().any(f))
            })
        };
        let mut feat = Feat {
            fx_shield: any_eff(&|e| {
                matches!(
                    e,
                    Effect::Shield { effects: true, .. }
                        | Effect::ShieldTarget { effects: true, .. }
                        | Effect::PassivePreventEffects { .. }
                        | Effect::PassivePreventEffectsAll { .. }
                        | Effect::PassiveBenchShield { effects: true, .. }
                        | Effect::NoBenchCounters
                        | Effect::CoinProtect
                        | Effect::Protect
                )
            }) || cards.iter().any(|c| c.prevent_effects),
            hp_mod: any_eff(&|e| matches!(e, Effect::PassiveHp { .. })) || cards.iter().any(|c| c.hp_bonus > 0),
            cost_mod: any_eff(&|e| matches!(e, Effect::CostLess { .. } | Effect::CostSet { .. } | Effect::StadiumCost { .. } | Effect::ToolCost { .. } | Effect::DefenderCostUp { .. }))
                || cards.iter().any(|c| c.attacks.iter().any(|a| a.free_if.is_some())),
            retreat_mod: any_eff(&|e| matches!(e, Effect::StadiumRetreat { .. } | Effect::ToolRetreatBoth { .. } | Effect::DefenderCostUp { .. })),
            on_damaged: any_eff(&|e| matches!(e, Effect::RetaliateNext { .. }))
                || cards.iter().any(|c| !c.on_damaged.is_empty() || c.ability.as_ref().map_or(false, |a| a.has_trigger(Trigger::OnDamaged))),
            end_turn: cards.iter().any(|c| !c.end_turn.is_empty() || c.end_turn_discard),
            energy_mod: any_eff(&|e| matches!(e, Effect::PassiveEnergyBoost { .. })) || cards.iter().any(|c| c.provides_if.is_some() || c.provides_flex.is_some() || c.attach_only.is_some()),
            energy_global: any_eff(&|e| matches!(e, Effect::PassiveEnergyBoost { .. })) || cards.iter().any(|c| c.provides_if.map_or(false, |x| x.cond.is_some())),
            survive: any_eff(&|e| matches!(e, Effect::PassiveSurvive { .. } | Effect::ToolSurvive { .. })),
            attack_twice: any_eff(&|e| matches!(e, Effect::AttackTwice)),
            boomerang: cards.iter().any(|c| c.boomerang),
            no_bench_counters: any_eff(&|e| matches!(e, Effect::NoBenchCounters)),
            bench_size: any_eff(&|e| matches!(e, Effect::BenchSize { .. })),
            evolve_mod: any_eff(&|e| matches!(e, Effect::EvolveAnytime { .. } | Effect::PassiveEvolveEarly | Effect::PassiveEvolvesInto { .. } | Effect::Devolve { .. } | Effect::PlayOnlyBySwap)),
            to_bench: cards.iter().any(|c| c.ability.as_ref().map_or(false, |a| a.has_trigger(Trigger::OnToBench) || a.has_trigger(Trigger::OnToActive))),
            bench_attacks: any_eff(&|e| matches!(e, Effect::PassiveUseBenchAttacks { .. } | Effect::PassiveUsePrevEvoAttacks)),
            hand_ability: cards.iter().any(|c| c.ability.as_ref().map_or(false, |a| a.has_trigger(Trigger::InHand))),
            ..Default::default()
        };
        // ---- R5 P0 ----
        feat.xfilter = !xfilters.is_empty();
        feat.energy_effects = cards.iter().any(|c| c.kind == Kind::Energy && !c.effects.is_empty());
        // ---- R5 P1 ----
        feat.counts = any_eff(&|e| e.uses_count()) || cards.iter().any(|c| c.attacks.iter().any(|a| a.cost_if.is_some()));
        feat.opp_cost = any_eff(&|e| matches!(e, Effect::PassiveOppCost { .. }));
        feat.cost_mod |= feat.opp_cost || cards.iter().any(|c| c.attacks.iter().any(|a| a.cost_if.is_some()));
        // ---- R5 P2 ----
        feat.dmg_mod = any_eff(&|e| {
            matches!(
                e,
                Effect::StadiumReduce { .. }
                    | Effect::PassivePreventIfGe { .. }
                    | Effect::PassiveWeakenOpp { .. }
                    | Effect::PassiveWeaknessMult { .. }
                    | Effect::PassiveIgnoreEffects
                    | Effect::DefenderWeakness { .. }
                    | Effect::BoostNext { .. }
                    | Effect::BoostThisTurn { .. }
                    | Effect::ToolShield { .. }
                    | Effect::Shield { max_damage: 1.., .. }
                    | Effect::PassiveReduce { attacker: FRef(0..=0xFFFE), .. }
                    | Effect::PassiveReduceAll { prevent: true, .. }
                    | Effect::PassiveReduceAll { attacker: FRef(0..=0xFFFE), .. }
                    | Effect::PassiveReduceAll { bench_only: true, .. }
                    | Effect::PassiveTypes { .. }
                    | Effect::Shield { team: FRef(0..=0xFFFE), .. }
                    | Effect::ReduceDamageNext { attacker: FRef(0..=0xFFFE), .. }
            )
        });
        feat.hp_all = any_eff(&|e| matches!(e, Effect::PassiveHpAll { .. }));
        feat.dmg_memory = any_eff(&|e| {
            matches!(
                e,
                Effect::RetaliateNext { equal: true, .. }
                    | Effect::DamageAttacker { per_x: true, .. }
                    | Effect::HealSelf { from_damage: true, .. }
                    | Effect::DiscardSource
                    | Effect::SkipUnless { cond: Cond::KoByThisAttack, .. }
                    | Effect::SkipIf { cond: Cond::KoByThisAttack, .. }
            )
        });
        feat.checkup_mod = any_eff(&|e| matches!(e, Effect::CheckupExtra { .. } | Effect::Status { counters: 1.., .. } | Effect::CoinStatus { counters: 1.., .. }))
            || cards.iter().any(|c| c.ability.as_ref().map_or(false, |a| a.has_trigger(Trigger::OnCheckup)));
        feat.stack_dedup = cards.iter().any(|c| c.ability.as_ref().map_or(false, |a| a.no_stack));
        feat.ptypes = any_eff(&|e| matches!(e, Effect::PassiveTypes { .. }));
        feat.reflip = any_eff(&|e| matches!(e, Effect::ToolReflip { .. }));
        feat.watch = cards.iter().any(|c| c.ability.as_ref().map_or(false, |a| a.watch.is_some()));
        feat.live_ability = filters.iter().any(|f| f.has_ability.is_some())
            || any_eff(&|e| match e {
                Effect::PassiveImmune { filter } | Effect::PassiveReduceAll { filter, .. } | Effect::StadiumHp { filter, .. } | Effect::BenchPenalty { filter, .. } => filter.has_ability.is_some(),
                Effect::PassiveBoost { filter, vs, .. } => filter.has_ability.is_some() || vs.as_ref().map_or(false, |v| v.has_ability.is_some()),
                Effect::CountersEach { filter: Some(f), .. } => f.has_ability.is_some(),
                _ => false,
            });
        // a live `has_ability` inside an ability-lock filter would recurse (ability_off -> pmatch -> ability_off)
        if let Some(c) = cards.iter().find(|c| {
            c.effects.iter().chain(c.ability.iter().flat_map(|a| a.effects.iter())).any(|e| matches!(e, Effect::NoAbilities { filter } | Effect::PassiveAbilityLock { filter, .. } if filter.has_ability.is_some()))
        }) {
            return Err(format!("card {}: `has_ability` is not allowed in an ability-lock filter", c.name));
        }
        // ---- R5 P3 ----
        feat.retreat2 = any_eff(&|e| matches!(e, Effect::PassiveRetreat { .. } | Effect::PassiveRetreatCoin | Effect::RetreatLockNext { .. }));
        feat.locks2 = any_eff(&|e| {
            matches!(
                e,
                Effect::OppSupporterLock
                    | Effect::AttackLockNext { .. }
                    | Effect::DefenderLock { .. }
                    | Effect::DefenderTrap { .. }
                    | Effect::PassiveNoHeal { .. }
                    | Effect::LockThisAttackNext { until_leaves_active: true }
                    | Effect::PassiveFirstTurnAttack
                    | Effect::SetupActiveAnyStage
                    | Effect::KeepConfusion
            )
        }) || cards.iter().any(|c| c.stadium_after.is_some());
        feat.delayed = any_eff(&|e| matches!(e, Effect::Delayed { .. }));
        feat.triggers2 = any_eff(&|e| matches!(e, Effect::DefenderTrap { .. } | Effect::DefenderLock { end_turn_on_attach: true, .. }))
            || cards.iter().any(|c| {
                c.ability.as_ref().map_or(false, |a| {
                    [Trigger::OppAttachFromHand, Trigger::OwnAttachFromHand, Trigger::OppEvolveFromHand, Trigger::OppActiveToBench, Trigger::AllyMovedUp].iter().any(|&t| a.has_trigger(t))
                })
            });
        feat.tool_attacks = cards.iter().any(|c| c.kind == Kind::Tool && !c.attacks.is_empty());
        // delayed effects are checked at the end of each turn (`end_of_turn`)
        feat.end_turn |= feat.delayed || feat.triggers2;
        // `Delayed{n}` covers the rest of its list (it runs from there to the end when it fires); only in
        // attacks and Trainer / Stadium lists
        for c in &cards {
            let lists = c.attacks.iter().map(|a| (true, &a.effects[..])).chain([(true, &c.effects[..]), (false, &c.on_attach[..]), (false, &c.on_damaged[..]), (false, &c.end_turn[..]), (false, &c.action[..])]).chain(c.modes.iter().map(|m| (true, &m[..])));
            let ab = c.ability.as_ref().map(|a| (false, &a.effects[..]));
            for (ok, l) in lists.chain(ab) {
                for (i, e) in l.iter().enumerate() {
                    if let Effect::Delayed { n, .. } = *e {
                        if !ok || i + 1 + n as usize != l.len() || n == 0 {
                            return Err(format!("{}: Delayed must cover the rest of an attack / Trainer effect list (n = {} at effect {i} of {})", c.name, n, l.len()));
                        }
                    }
                }
            }
        }
        // ---- R5 P4 ----
        feat.prize_mod = any_eff(&|e| matches!(e, Effect::PassivePrize { .. } | Effect::StadiumPrize { .. } | Effect::PassiveKoTo { .. }));
        feat.opp_actions = any_eff(&|e| matches!(e, Effect::ByOpp { .. } | Effect::UseTrainer { .. }));
        feat.info_ops = any_eff(&|e| matches!(e, Effect::PrizeFaceUp { .. } | Effect::PrizeHandSwap));
        feat.no_return = any_eff(&|e| matches!(e, Effect::PassiveNoReturnToHand { .. }));
        feat.no_recover = cards.iter().any(|c| c.no_recover);
        // ---- R5 P5 ----
        let rule_ops = |c: &CardDef| matches!(c.kind, Kind::Item | Kind::Supporter) && c.effects.iter().chain(c.modes.iter().flatten()).any(Effect::public_rule_op);
        feat.trainer_rule = cards.iter().any(rule_ops);
        feat.tool_status = any_eff(&|e| matches!(e, Effect::ToolStatusImmune { .. }));
        feat.boomerang_hand = cards.iter().any(|c| c.boomerang_hand);
        feat.hand_on_attach = cards.iter().any(|c| c.kind == Kind::Energy && !c.on_attach.is_empty())
            && any_eff(&|e| matches!(e, Effect::Attach { from: Src::Hand, .. } | Effect::AttachFromHand { .. }));
        feat.fx_all_mine = any_eff(&|e| matches!(e, Effect::PassivePreventEffects { all_mine: true, .. }));
        // ---- FINAL C ----
        feat.multi_tool = any_eff(&|e| matches!(e, Effect::PassiveToolSlots { .. }));
        feat.milled = cards.iter().any(|c| c.ability.as_ref().map_or(false, |a| a.has_trigger(Trigger::MilledByOpp)));
        feat.on_checkup = cards.iter().any(|c| c.ability.as_ref().map_or(false, |a| a.has_trigger(Trigger::OnCheckup)));
        feat.koto_opt = any_eff(&|e| matches!(e, Effect::PassiveKoTo { optional: true, .. }));
        // the drain point of the trigger queue (Startling Drop resolves there)
        feat.triggers2 |= feat.milled;
        feat.end_turn |= feat.milled;
        // a Pokémon Tool's attacks: codes ATK_TOOL | j (first Tool, j < 4) / ATK_TOOL | 4 | j (second Tool)
        if let Some(c) = cards.iter().find(|c| c.kind == Kind::Tool && c.attacks.len() > 4) {
            return Err(format!("{}: a Pokémon Tool may have at most 4 attacks (Action::Attack codes)", c.name));
        }
        // a "you may" PassiveKoTo: attached cards (`cards`) to the hand only
        if let Some(c) = cards.iter().find(|c| c.ability.as_ref().map_or(false, |a| a.effects.iter().any(|e| matches!(e, Effect::PassiveKoTo { optional: true, cards, dest, .. } if cards.is_none() || *dest != EDest::Hand)))) {
            return Err(format!("{}: an optional PassiveKoTo needs `cards` and dest Hand", c.name));
        }
        // ---- FINAL A ----
        feat.heal_mult = any_eff(&|e| matches!(e, Effect::HealMult { .. }));
        feat.def_ko_prize = any_eff(&|e| matches!(e, Effect::DefenderKoPrizeNext { .. }));
        feat.conf_n = any_eff(&|e| matches!(e, Effect::Status { status: Status::Confused, counters: 1.. } | Effect::CoinStatus { status: Status::Confused, counters: 1.. }));
        feat.fossils = !twins.is_empty();
        feat.first_twin = twins.first().map_or(u16::MAX, |&(_, t, _)| t as u16);
        for &(i, t, si) in &twins {
            cards[i].play_as = t as u16;
            cards[t].twin_of = i as u16;
            cards[t].no_status = si;
            // the twin is not a card of its own: the deck builder never adds it
            cards[t].stronger = true;
        }
        for c in cards.iter_mut() {
            c.rule_ops = feat.trainer_rule && rule_ops(c);
        }
        let any_status_immune = any_status_immune || feat.fossils || feat.tool_status;
        // ---- FINAL B ----
        if let Some(c) = cards.iter().find(|c| {
            c.effects.iter().chain(c.attacks.iter().flat_map(|a| a.effects.iter())).chain(c.modes.iter().flatten()).chain(c.ability.iter().flat_map(|a| a.effects.iter())).any(|e| {
                matches!(*e, Effect::Search { dest: Dst::Reveal, from, .. } if from != Src::Hand) || matches!(*e, Effect::Search { any_stage: true, dest, .. } if dest != Dst::Bench)
            })
        }) {
            return Err(format!("card {}: Search `dest: Reveal` needs `from: Hand`, `any_stage` needs `dest: Bench`", c.name));
        }

        // root of each evolution line (Stage 2 -> its Basic) for Rare Candy
        let by_nid: HashMap<u16, usize> = cards.iter().enumerate().map(|(i, c)| (c.name_id, i)).collect();
        for i in 0..cards.len() {
            if cards[i].is_pokemon() {
                let mut cur = i;
                let mut guard = 0;
                while cards[cur].stage > 0 && guard < 3 {
                    match by_nid.get(&cards[cur].from) {
                        Some(&j) => cur = j,
                        None => break,
                    }
                    guard += 1;
                }
                cards[i].root = cards[cur].name_id;
            }
        }
        // [perf] name ids some card evolves from (`has_line`)
        let mut line_from = vec![false; cards.iter().map(|c| c.from as usize + 1).max().unwrap_or(0)];
        for c in &cards {
            line_from[c.from as usize] = true;
        }
        let pflags = cards.iter().map(pf::of).collect();
        Ok(Pool { cards, by_name, names, ambiguous, any_passive_weakness, any_cant_attack_unless, filters, any_status_immune, any_ability_lock, any_play_lock, any_no_counter_move, feat, xfilters, count_lists, line_from, pflags })
    }

    /// The filter an `FRef` points at (`FRef::NONE` = match everything).
    #[inline]
    pub fn f(&self, r: FRef) -> Option<&CardFilter> {
        if r.is_none() {
            None
        } else {
            self.filters.get(r.0 as usize)
        }
    }
    /// Does card `c` pass the out-of-line filter `r`?
    #[inline]
    pub fn fmatch(&self, r: FRef, c: u16) -> bool {
        self.f(r).map_or(true, |f| f.matches(self.card(c)))
    }

    #[inline]
    pub fn card(&self, id: u16) -> &CardDef {
        &self.cards[id as usize]
    }
    #[inline]
    pub fn is_basic(&self, id: u16) -> bool {
        self.cards[id as usize].is_basic()
    }
    /// Look up by key or printing id, or by name when only one version has that name.
    pub fn id(&self, name: &str) -> Option<u16> {
        self.by_name.get(name).copied()
    }
    /// How a deck file should refer to this card.
    pub fn label(&self, id: u16) -> String {
        let c = &self.cards[id as usize];
        if self.ambiguous.contains(&c.name) {
            format!("{} [{}]", c.name, c.key)
        } else {
            c.name.clone()
        }
    }
    pub fn len(&self) -> usize {
        self.cards.len()
    }
    /// `pf::*` bits of card `id`.
    #[inline]
    pub fn pf(&self, id: u16) -> u32 {
        self.pflags[id as usize]
    }
    /// Does some card evolve from name id `nid` (`cards.iter().any(|e| e.from == nid)`, cached)?
    #[inline]
    pub fn has_line(&self, nid: u16) -> bool {
        self.line_from.get(nid as usize).copied().unwrap_or(false)
    }
}
