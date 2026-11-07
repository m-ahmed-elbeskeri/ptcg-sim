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
    pub fn contains(&self, sub: &Name32) -> bool {
        let (h, n) = (self.as_bytes(), sub.as_bytes());
        n.is_empty() || h.windows(n.len()).any(|w| w == n)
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
            o => return Err(serde::de::Error::custom(format!("from: {o} (Attacks | Abilities)"))),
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
}

thread_local! {
    /// filters referenced by `FRef`, collected while one `Pool::from_json` parses (moved into `Pool.filters`)
    static FILTERS: std::cell::RefCell<Vec<CardFilter>> = const { std::cell::RefCell::new(Vec::new()) };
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
#[derive(Clone, Copy, Debug, PartialEq, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CardFilter {
    #[serde(default)]
    pub kind: Option<FKind>,
    #[serde(default)]
    pub stage: Option<u8>,
    #[serde(default)]
    pub evolution: Option<bool>,
    #[serde(default)]
    pub max_hp: Option<u16>,
    #[serde(default)]
    pub rule_box: Option<bool>,
    #[serde(default)]
    pub ex: Option<bool>,
    #[serde(default)]
    pub tera: Option<bool>,
    #[serde(default)]
    pub mega: Option<bool>,
    /// Pokémon type, or the type a basic energy provides
    #[serde(rename = "type", default)]
    pub etype: Option<EType>,
    #[serde(default)]
    pub not_type: Option<EType>,
    #[serde(default)]
    pub owner: Option<Owner>,
    /// exact card name, e.g. "Pikachu ex"
    #[serde(default)]
    pub name: Option<Name32>,
    /// Pokémon whose ability has this name, e.g. "Hide 'n' Sneak"
    #[serde(default)]
    pub ability: Option<Name32>,
    /// card name is not this
    #[serde(default)]
    pub not_name: Option<Name32>,
    /// card name contains this substring (e.g. "Colress")
    #[serde(default)]
    pub name_has: Option<Name32>,
    /// Pokémon has (true) / has no (false) Ability
    #[serde(default)]
    pub has_ability: Option<bool>,
    /// Pokémon's ability is not this one (a Pokémon without an Ability matches)
    #[serde(default)]
    pub not_ability: Option<Name32>,
    /// type is one of these (`["Psychic","Metal"]`)
    #[serde(default, deserialize_with = "de_types")]
    pub types: Option<u16>,
    #[serde(default)]
    pub future: Option<bool>,
    #[serde(default)]
    pub ancient: Option<bool>,
    /// Pokémon whose Ability Knocks Out its own Pokémon (Damp)
    #[serde(default)]
    pub ability_kos_self: Option<bool>,
    /// evolves from a Pokémon with this name
    #[serde(default)]
    pub evolves_from: Option<Name32>,
    /// ACE SPEC card
    #[serde(default)]
    pub ace_spec: Option<bool>,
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
#[serde(tag = "c")]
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
}

impl Cond {
    /// Conditions that read the registers set by earlier effects of the same list:
    /// inside attacks they are evaluated where they stand, after preceding side effects.
    pub fn reads_registers(&self) -> bool {
        matches!(self, Cond::XGe { .. } | Cond::SelHasActive)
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
}
impl ESlot {
    #[inline]
    pub fn opp(self) -> bool {
        matches!(self, ESlot::OppAny | ESlot::OppActive | ESlot::OppBench | ESlot::OppOther)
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
}

/// The effect vocabulary (see EFFECTS.md).
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(tag = "op")]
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
    Status { status: Status },
    CoinStatus { status: Status },
    SelfDamage { amount: u16 },
    /// damage to 1 of the opponent's Benched Pokémon (matching `filter`), the attacker's choice
    Snipe {
        amount: u16,
        #[serde(default)]
        filter: FRef,
    },
    /// damage to each of the opponent's Benched Pokémon (`both`: also mine)
    SpreadBench {
        amount: u16,
        #[serde(default)]
        both: bool,
    },
    HealSelf { amount: u16 },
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
        amount: u16,
        #[serde(default)]
        target: EffTarget,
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
    DamageAttacker { amount: u16 },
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
    ToolRetreat { n: u8 },
    // ---- stadium passives ----
    StadiumHp { amount: i16, filter: CardFilter },
    NoTools,
    NoAbilities { filter: CardFilter },
    /// Pokémon put onto the Bench from hand during their owner's turn get damage (Risky Ruins)
    BenchPenalty { amount: u16, filter: CardFilter },
    // ---- damage counters (not affected by Weakness/Resistance) ----
    /// put n counters on the best opponent target (KO first); where: Any | Active | Bench
    PlaceCounters { n: u8, #[serde(default)] r#where: Where },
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
    /// attack: put the attacker and all attached cards into my hand
    SelfToHand,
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
    PassiveReduce { amount: u16 },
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
    ReduceDamageNext { amount: u16 },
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
    /// discard the top n cards of the opponent's deck
    MillOpp { n: u8 },
    /// heal `amount` from each of my Pokémon (`where`: Any | Active | Bench)
    HealAll {
        amount: u16,
        #[serde(default)]
        r#where: Where,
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
    PassiveReduceAll { amount: u16, filter: CardFilter },
    // ---- round 1 (FEATURES.md F02-F17) ----
    /// "you may": the player decides (YesNo) whether the next `n` effects happen.
    /// Auto-declined when the next effect can't be done.
    Optional { n: u8 },
    /// the card/ability/attack can only be used if `cond` is false
    RequireNot { cond: Cond },
    /// if `cond` is true, skip the next n effects
    SkipIf { cond: Cond, n: u8 },
    /// attack: if `cond` is false the attack does nothing (it stays usable)
    FailUnless { cond: Cond },
    /// attack flag: Resistance is not applied
    IgnoreResistance,
    /// Knock Out the opponent's Active (`OppActive`) or both Active Pokémon (`BothActive`); not damage
    KnockOut {
        #[serde(default)]
        r#where: KoWhere,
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
    /// flip `flips` coins: X = heads
    CoinCount { flips: u8 },
    /// draw until my hand has as many cards as I have Pokémon in play matching `filter`
    DrawUntilInPlay {
        #[serde(default)]
        filter: CardFilter,
    },
    /// attack damage scaler: per × X (X from an earlier counting effect of this attack)
    PerX { per: u16 },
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
    },
    /// ability: this Pokémon switches with my Active Pokémon
    SwitchSelfIn,
    /// attack: during my next turn this Pokémon can't use this attack
    LockThisAttackNext,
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
        n: u8,
        #[serde(default)]
        upto: bool,
        #[serde(default)]
        sides: Sides,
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
    },
    /// passive: prevent all effects of the opponent's attacks done to my Pokémon matching `filter`
    PassivePreventEffectsAll {
        #[serde(default)]
        filter: FRef,
    },
    /// stadium: no damage counters are put on Benched Pokémon by effects of the opponent's attacks / abilities
    NoBenchCounters,
    /// passive: this Pokémon gets +amount HP
    PassiveHp { amount: u16 },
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
    /// passive: this Pokémon's attack `attack` (all if absent) costs n (+1 per Prize the opponent has taken
    /// with `per: "OppPrizesTaken"`) Colorless less
    CostLess {
        #[serde(default)]
        attack: Option<Name32>,
        #[serde(default)]
        n: u8,
        #[serde(default)]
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
        set: u8,
        #[serde(default)]
        filter: FRef,
    },
    /// tool: while the holder is Active, both Active Pokémon's Retreat Cost is `delta` Colorless more
    ToolRetreatBoth { delta: u8 },
    /// attack: during the opponent's next turn, if this Pokémon is damaged by an attack, n counters on the
    /// Attacking Pokémon
    RetaliateNext { counters: u8 },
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
    ShuffleOppBench { targets: u8 },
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
}

fn edest_hand() -> EDest {
    EDest::Hand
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

/// `CostLess.per`
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
pub enum CostPer {
    OppPrizesTaken,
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

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Deserialize)]
pub enum KoWhere {
    #[default]
    OppActive,
    BothActive,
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
        )
    }
    /// Effects that produce the X register (counted picks); before a `PerX` they run in pass 0.
    pub fn sets_x(&self) -> bool {
        matches!(
            self,
            Effect::DiscardEnergy { .. } | Effect::MoveEnergy { .. } | Effect::DiscardFromHand { .. } | Effect::Search { .. } | Effect::Attach { .. } | Effect::DiscardStadium { .. } | Effect::HandToBottom { .. } | Effect::CoinCount { .. }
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
    /// bit i: effect i resolves before the damage (pass 0): scalers, flags, and X-producing
    /// effects followed later by a `PerX`. Effects past 32 are always pass 1.
    pub pass0: u32,
    /// "ignore all Energy in this attack's cost" while this holds (F20)
    pub free_if: Option<Cond>,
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
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawAbility {
    name: String,
    #[serde(default)]
    trigger: Trigger,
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
    #[serde(default)]
    boomerang: bool,
    #[serde(default)]
    damage_minus: u16,
    #[serde(default)]
    end_turn: Vec<Effect>,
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
            _ => continue,
        };
        return t;
    }
    Target::None
}

impl Pool {
    pub fn load(path: &str) -> Result<Pool, String> {
        let text = std::fs::read_to_string(path).map_err(|e| format!("{path}: {e}"))?;
        Pool::from_json(&text)
    }

    pub fn from_json(text: &str) -> Result<Pool, String> {
        FILTERS.with(|t| t.borrow_mut().clear());
        let raw: Result<Vec<RawCard>, _> = serde_json::from_str(text);
        let filters = FILTERS.with(|t| std::mem::take(&mut *t.borrow_mut()));
        let raw = raw.map_err(|e| format!("cards json: {e}"))?;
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
                // pass 0: scalers / flags, and X-producing effects that a later PerX reads
                let mut pass0 = 0u32;
                for (i, e) in a.effects.iter().enumerate().take(32) {
                    if e.is_scaler() || (e.sets_x() && a.effects[i + 1..].iter().any(|x| matches!(x, Effect::PerX { .. }))) {
                        pass0 |= 1 << i;
                    }
                }
                for (i, e) in a.effects.iter().enumerate().take(32) {
                    if matches!(e, Effect::ToTarget { .. } | Effect::CopyAttack { .. }) {
                        pass0 |= 1 << i;
                    }
                }
                attacks.push(AttackDef { name: a.name, cost, cost_total: a.cost.len() as u8, damage: a.damage, effects: a.effects, todo: a.todo, pass0, free_if: a.free_if });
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
                    let optional = a.optional.unwrap_or(matches!(a.trigger, Trigger::OnBench | Trigger::OnEvolve));
                    Some(AbilityDef { name: a.name, effects: a.effects, trigger: a.trigger, todo: a.todo, group: 0, unlimited, optional, active_only: a.active_only.unwrap_or(true), ko_only: a.ko_only })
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
                boomerang: r.boomerang,
                damage_minus: r.damage_minus,
                end_turn: r.end_turn,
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
        let feat = Feat {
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
                || cards.iter().any(|c| !c.on_damaged.is_empty() || c.ability.as_ref().map_or(false, |a| a.trigger == Trigger::OnDamaged)),
            end_turn: cards.iter().any(|c| !c.end_turn.is_empty() || c.end_turn_discard),
            energy_mod: any_eff(&|e| matches!(e, Effect::PassiveEnergyBoost { .. })) || cards.iter().any(|c| c.provides_if.is_some() || c.provides_flex.is_some() || c.attach_only.is_some()),
            energy_global: any_eff(&|e| matches!(e, Effect::PassiveEnergyBoost { .. })) || cards.iter().any(|c| c.provides_if.map_or(false, |x| x.cond.is_some())),
            survive: any_eff(&|e| matches!(e, Effect::PassiveSurvive { .. } | Effect::ToolSurvive { .. })),
            attack_twice: any_eff(&|e| matches!(e, Effect::AttackTwice)),
            boomerang: cards.iter().any(|c| c.boomerang),
            no_bench_counters: any_eff(&|e| matches!(e, Effect::NoBenchCounters)),
            bench_size: any_eff(&|e| matches!(e, Effect::BenchSize { .. })),
            evolve_mod: any_eff(&|e| matches!(e, Effect::EvolveAnytime { .. } | Effect::PassiveEvolveEarly | Effect::PassiveEvolvesInto { .. } | Effect::Devolve { .. } | Effect::PlayOnlyBySwap)),
            to_bench: cards.iter().any(|c| c.ability.as_ref().map_or(false, |a| matches!(a.trigger, Trigger::OnToBench | Trigger::OnToActive))),
            bench_attacks: any_eff(&|e| matches!(e, Effect::PassiveUseBenchAttacks { .. } | Effect::PassiveUsePrevEvoAttacks)),
            hand_ability: cards.iter().any(|c| c.ability.as_ref().map_or(false, |a| a.trigger == Trigger::InHand)),
        };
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
        Ok(Pool { cards, by_name, names, ambiguous, any_passive_weakness, any_cant_attack_unless, filters, any_status_immune, any_ability_lock, any_play_lock, any_no_counter_move, feat })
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
}
