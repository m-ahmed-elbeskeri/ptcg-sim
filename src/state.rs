//! Game state: plain fixed-size data (no heap), so a whole game is `Copy` and
//! cloning it for search is a ~2 KB memcpy.

use crate::cards::{Dst, Src, N_TYPES};
use crate::rng::Rng;

pub const NONE: u16 = u16::MAX;
pub const MAX_ENERGY: usize = 16;
/// Pokémon in play per player: the Active + up to 8 Benched (Area Zero Underdepths, F27)
pub const MAX_SLOTS: usize = 9;
/// the normal Bench size
pub const BENCH: usize = 5;
pub const NO_WINNER: u8 = 255;
pub const DRAW: u8 = 2;

// special-condition bits (they live on the player because only the Active has them)
pub const POISON: u8 = 1;
pub const BURN: u8 = 2;
pub const ASLEEP: u8 = 4;
pub const PARA: u8 = 8;
pub const CONF: u8 = 16;

#[derive(Clone, Copy)]
pub struct Zone<const N: usize> {
    pub len: u8,
    pub c: [u16; N],
}

impl<const N: usize> Zone<N> {
    pub const fn new() -> Self {
        Zone { len: 0, c: [NONE; N] }
    }
    #[inline]
    pub fn len(&self) -> usize {
        self.len as usize
    }
    #[inline]
    pub fn is_empty(&self) -> bool {
        self.len == 0
    }
    #[inline]
    pub fn push(&mut self, x: u16) {
        debug_assert!((self.len as usize) < N, "zone overflow");
        if (self.len as usize) < N {
            self.c[self.len as usize] = x;
            self.len += 1;
        }
    }
    /// push, or drop the card if the zone is full (bounded memories such as `known_hand`)
    #[inline]
    pub fn push_capped(&mut self, x: u16) {
        if (self.len as usize) < N {
            self.c[self.len as usize] = x;
            self.len += 1;
        }
    }
    #[inline]
    pub fn pop(&mut self) -> Option<u16> {
        if self.len == 0 {
            None
        } else {
            self.len -= 1;
            Some(self.c[self.len as usize])
        }
    }
    #[inline]
    pub fn swap_remove(&mut self, i: usize) -> u16 {
        let x = self.c[i];
        self.len -= 1;
        self.c[i] = self.c[self.len as usize];
        x
    }
    #[inline]
    pub fn as_slice(&self) -> &[u16] {
        &self.c[..self.len as usize]
    }
    #[inline]
    pub fn as_mut_slice(&mut self) -> &mut [u16] {
        let n = self.len as usize;
        &mut self.c[..n]
    }
    #[inline]
    pub fn position(&self, x: u16) -> Option<usize> {
        self.as_slice().iter().position(|&y| y == x)
    }
    pub fn clear(&mut self) {
        self.len = 0;
    }
}

/// A Pokémon in play (Active = slot 0, Bench = 1..n).
#[derive(Clone, Copy)]
pub struct Slot {
    pub stack: [u16; 3], // evolution stack, top = current card
    pub depth: u8,
    pub energy: [u16; MAX_ENERGY],
    pub n_energy: u8,
    pub ecount: [u8; N_TYPES], // energy units provided, by type
    pub eany: u8,              // units that count as any type
    pub etotal: u8,
    pub damage: u16,
    pub tool: u16,
    pub entered: u16, // turn it was played or last evolved
    pub no_attack_turn: u16,
    pub ability_turn: u16,
    /// can't retreat during this turn number
    pub no_retreat_turn: u16,
    /// shield (F19) during this turn number: `shield_flags` (`sh::*`) from attackers matching the
    /// `attacker` filter of the Shield / ShieldTarget effect at `shield_ref`
    pub shield_turn: u16,
    pub shield_flags: u8,
    pub shield_ref: EffRef,
    /// takes `reduce_amt` less attack damage during this turn number
    pub reduce_turn: u16,
    pub reduce_amt: u16,
    /// its attacks do `weaken_amt` less damage during this turn number
    pub weaken_turn: u16,
    pub weaken_amt: u16,
    /// identity of this Pokémon while in play (per-player counter, kept through evolution)
    pub uid: u8,
    /// turn it moved from the Bench to the Active Spot during its owner's turn
    pub up_turn: u16,
    /// turn it was last healed (by at least 10)
    pub healed_turn: u16,
    /// has no Weakness during this turn number
    pub no_weak_turn: u16,
    /// attacks (bit i = attack i) it can't use during turn `atk_lock_turn` (F06)
    pub atk_lock: u8,
    pub atk_lock_turn: u16,
    /// turn it last took damage from an attack (F07)
    pub atk_hit_turn: u16,
    // ---- round 3 ----
    /// during this turn its attacks cost `cost_up_atk` and its Retreat `cost_up_ret` more Colorless (F20)
    pub cost_up_turn: u16,
    pub cost_up_atk: u8,
    pub cost_up_ret: u8,
    /// during this turn: when damaged by an attack, `retal_n` counters on the Attacking Pokémon (F24)
    pub retal_turn: u16,
    pub retal_n: u8,
    /// flexible energy units (F21): `flex_n[k]` units, each paying one of the types in `flex_m[k]`
    pub flex_m: [u16; 2],
    pub flex_n: [u8; 2],
    // ---- round 4 ----
    /// can't evolve during this turn number (devolved by Strange Timepiece, F26)
    pub no_evolve_turn: u16,
    /// takes `vuln_amt` more damage from attacks during this turn number (Pouncing Trap)
    pub vuln_turn: u16,
    pub vuln_amt: u16,
    // ---- round 5: each package adds its Slot fields below its anchor (and in `Slot::EMPTY`) ----
    // ---- R5 P1 ----
    // ---- R5 P2 ----
    /// [P2, F36] during turn `dm_boost_turn` its attacks do `dm_boost_amt` × 10 more damage to the opponent's
    /// Active (`dm_boost_atk`: attack index, `BOOST_ANY` / `BOOST_KEEP` = every attack; KEEP: not an effect of
    /// an attack, stays on the Bench)
    pub dm_boost_turn: u16,
    pub dm_boost_amt: u8,
    pub dm_boost_atk: u8,
    /// [P2, F36] its Weakness is `dm_weak` (an EType) through turn `dm_weak_turn`
    pub dm_weak_turn: u16,
    pub dm_weak: u8,
    /// [P2, F37] damage taken from attacks (/ 10, saturating) during turn `dm_taken_turn`
    pub dm_taken_turn: u16,
    pub dm_taken: u8,
    /// [P2, F36] `reduce_amt` applies only to attackers matching this filter (`FRef.0`; u16::MAX = all)
    pub dm_reduce_vs: u16,
    // ---- R5 P3 ----
    /// during turn `lk_turn` the `lk::*` locks in `lk_bits` apply to this Pokémon (DefenderLock / DefenderTrap, F42 / F43)
    pub lk_turn: u16,
    pub lk_bits: u8,
    /// DefenderTrap: counters per Energy attached from hand
    pub trap_n: u8,
    /// attacks (bit i = attack i) it can't use until it leaves the Active Spot (F42)
    pub atk_lock_perm: u8,
    /// turn a `Delayed{on: Defending}` effect was keyed to it (cleared when it moves to the Bench / evolves)
    pub dly_turn: u16,
    // ---- R5 P4 ----
    // ---- R5 P5 ----
    // ---- FINAL C ----
    /// a second Pokémon Tool (Rotom ex Multi Adapter: `PassiveToolSlots`); NONE unless `tool` is set too
    pub tool2: u16,
}

/// [P2] `Slot.dm_boost_atk`: every attack (an attack's boost) / every attack, kept on the Bench (an Ability's)
pub const BOOST_ANY: u8 = 0xFF;
pub const BOOST_KEEP: u8 = 0xFE;

/// Slot.shield_flags bits
pub mod sh {
    /// prevent damage from attacks
    pub const DMG: u8 = 1;
    /// prevent effects of attacks
    pub const FX: u8 = 2;
    /// not an effect of an attack (Trainer-granted): stays when the Pokémon moves to the Bench
    pub const KEEP: u8 = 4;
}

impl Slot {
    pub const EMPTY: Slot = Slot {
        stack: [NONE; 3],
        depth: 0,
        energy: [NONE; MAX_ENERGY],
        n_energy: 0,
        ecount: [0; N_TYPES],
        eany: 0,
        etotal: 0,
        damage: 0,
        tool: NONE,
        entered: 0,
        no_attack_turn: 0,
        ability_turn: 0,
        no_retreat_turn: 0,
        shield_turn: 0,
        shield_flags: 0,
        shield_ref: EffRef::NONE,
        reduce_turn: 0,
        reduce_amt: 0,
        weaken_turn: 0,
        weaken_amt: 0,
        uid: 0,
        up_turn: 0,
        healed_turn: 0,
        no_weak_turn: 0,
        atk_lock: 0,
        atk_lock_turn: 0,
        atk_hit_turn: 0,
        cost_up_turn: 0,
        cost_up_atk: 0,
        cost_up_ret: 0,
        retal_turn: 0,
        retal_n: 0,
        flex_m: [0; 2],
        flex_n: [0; 2],
        no_evolve_turn: 0,
        vuln_turn: 0,
        vuln_amt: 0,
        // ---- R5 P1 ----
        // ---- R5 P2 ----
        dm_boost_turn: 0,
        dm_boost_amt: 0,
        dm_boost_atk: 0,
        dm_weak_turn: 0,
        dm_weak: 0,
        dm_taken_turn: 0,
        dm_taken: 0,
        dm_reduce_vs: u16::MAX,
        // ---- R5 P3 ----
        lk_turn: 0,
        lk_bits: 0,
        trap_n: 0,
        atk_lock_perm: 0,
        dly_turn: 0,
        // ---- R5 P4 ----
        // ---- R5 P5 ----
        // ---- FINAL C ----
        tool2: NONE,
    };
    pub fn new(card: u16, turn: u16) -> Slot {
        let mut s = Slot::EMPTY;
        s.stack[0] = card;
        s.depth = 1;
        s.entered = turn;
        s
    }
    #[inline]
    pub fn top(&self) -> u16 {
        self.stack[self.depth as usize - 1]
    }
    /// It can't use attack i during turn `turn` (locks for the same turn add up).
    #[inline]
    pub fn lock_attack(&mut self, turn: u16, i: u8) {
        if self.atk_lock_turn != turn {
            self.atk_lock = 0;
            self.atk_lock_turn = turn;
        }
        self.atk_lock |= 1 << i.min(7);
    }
    /// Effects of attacks end when the Pokémon moves to the Bench or evolves (F06).
    #[inline]
    pub fn clear_attack_effects(&mut self) {
        self.no_attack_turn = 0;
        self.no_retreat_turn = 0;
        if self.shield_flags & sh::KEEP == 0 {
            self.shield_turn = 0;
        }
        self.reduce_turn = 0;
        self.weaken_turn = 0;
        self.atk_lock_turn = 0;
        self.no_weak_turn = 0;
        self.cost_up_turn = 0;
        self.retal_turn = 0;
        self.vuln_turn = 0;
        // ---- R5 P1 ----
        // ---- R5 P2 ----
        if self.dm_boost_atk != BOOST_KEEP {
            self.dm_boost_turn = 0;
        }
        self.dm_weak_turn = 0;
        // ---- R5 P3 ----
        self.lk_turn = 0;
        self.atk_lock_perm = 0;
        self.dly_turn = 0;
        // ---- R5 P4 ----
        // ---- R5 P5 ----
    }
    // ---- FINAL C ---- Pokémon Tools (up to 2 with Multi Adapter)
    /// The attached Pokémon Tools (`tool`, then `tool2`; NONE = empty).
    #[inline]
    pub fn tools(&self) -> [u16; 2] {
        [self.tool, self.tool2]
    }
    /// How many Pokémon Tools are attached.
    #[inline]
    pub fn n_tools(&self) -> usize {
        (self.tool != NONE) as usize + (self.tool2 != NONE) as usize
    }
    /// Attach Tool `c` in the first free place (the caller checked there is room).
    #[inline]
    pub fn add_tool(&mut self, c: u16) {
        if self.tool == NONE {
            self.tool = c;
        } else {
            self.tool2 = c;
        }
    }
    /// Take Tool `c` off (the second one moves up); false if it isn't attached.
    #[inline]
    pub fn remove_tool(&mut self, c: u16) -> bool {
        if c == NONE {
            return false;
        }
        if self.tool2 == c {
            self.tool2 = NONE;
        } else if self.tool == c {
            self.tool = self.tool2;
            self.tool2 = NONE;
        } else {
            return false;
        }
        true
    }
}

#[derive(Clone, Copy)]
pub struct Player {
    pub deck: Zone<60>, // top of deck = last element
    pub hand: Zone<60>,
    pub discard: Zone<60>,
    pub prizes: Zone<6>,
    pub slots: [Slot; MAX_SLOTS],
    pub n: u8, // Pokémon in play
    /// true when the Active was KO'd and a new one has not been promoted yet
    /// (then slots[0..n] are all Bench Pokémon).
    pub need_active: bool,
    pub status: u8,
    pub attached: bool,
    pub supporter: bool,
    pub retreated: bool,
    pub stadium_played: bool,
    /// a Pokémon of mine was KO'd during the opponent's turn (in progress / last)
    pub ko_flag: bool,
    pub ko_last_turn: bool,
    /// the Pokémon (top cards) KO'd during the opponent's turn in progress / last turn
    pub ko_cards: [u16; MAX_SLOTS],
    pub ko_last_cards: [u16; MAX_SLOTS],
    pub bonuses: [Bonus; 4],
    pub n_bonus: u8,
    /// can't play Item cards during this turn number
    pub item_lock_turn: u16,
    /// ability once-per-turn groups used this turn (F02)
    pub groups_used: [u16; 4],
    pub n_groups: u8,
    /// uses of "as often as you like" abilities this turn (safety cap)
    pub unlimited_uses: u8,
    /// the Supporter played from hand this turn (NONE = none)
    pub supporter_card: u16,
    /// next Slot.uid
    pub next_uid: u8,
    /// last attack used by this player: attacker uid, card, attack index, turn
    pub last_atk_uid: u8,
    pub last_atk_card: u16,
    pub last_atk_idx: u8,
    pub last_atk_turn: u16,
    // ---- round 2 ----
    /// can't play Pokémon from hand to evolve / Stadium cards during this turn number (F06)
    pub evolve_lock_turn: u16,
    pub stadium_lock_turn: u16,
    /// this turn: extra Prizes when the opponent's Active is KO'd by an attack of a matching attacker
    /// (`prize_bonus_ref` = the TurnPrizeBonus effect) (F07)
    pub prize_bonus: u8,
    pub prize_bonus_ref: EffRef,
    /// a once-per-game prize reduction (Legacy Energy) was applied
    pub legacy_used: bool,
    /// bit k: ko_cards[k] / ko_last_cards[k] was KO'd by damage from an attack
    pub ko_by_atk: u16,
    pub ko_last_by_atk: u16,
    /// the Stadium's once-per-turn action was used this turn (F16)
    pub stadium_used: bool,
    /// deck cards whose identity and position the owner knows: top / bottom (F11)
    pub known_top: u8,
    pub known_bottom: u8,
    /// F29 public information (maintained when `Game.track_info`): for each card id, the most copies
    /// ever public at once (in play, discard, stadium, revealed hand)
    pub seen_c: [u16; MAX_SEEN],
    pub seen_n: [u8; MAX_SEEN],
    pub n_seen: u8,
    /// cards in this player's hand that the opponent has seen (revealed searches, cards returned from play)
    pub known_hand: Zone<16>,
    // ---- round 3 ----
    /// during this turn my Pokémon matching the TeamReduceNext effect at `team_red_ref` take `team_red_amt` less damage (F09)
    pub team_red_turn: u16,
    pub team_red_amt: u16,
    pub team_red_ref: EffRef,
    /// attacks used this turn (F22)
    pub attacks_done: u8,
    /// energy provision state of the last recount (F21): the working PassiveEnergyBoost (`e_boost`) and
    /// "I have more Prizes remaining than the opponent" (`e_more`)
    pub e_boost: EffRef,
    pub e_more: bool,
    // ---- round 4 ----
    /// the card whose attack was last used (`last_atk_idx` indexes its attacks): differs from
    /// `last_atk_card` (the attacker) for copied / Memory Helix attacks (F25)
    pub last_atk_def: u16,
    /// "during your next turn this Pokémon can't use <attack>" for a copied attack (F25): the Pokémon (uid),
    /// the attack (card, index) and the turn
    pub clock_uid: u8,
    pub clock_card: u16,
    pub clock_idx: u8,
    pub clock_turn: u16,
    /// during this turn number each Trainer played from hand needs heads (Quaking Fist)
    pub trainer_coin_turn: u16,
    // ---- round 5: each package adds its Player fields below its anchor (and in `Player::new`) ----
    // ---- R5 P1 ----
    /// [P1] Prizes remaining at the start of this player's current / last turn, and the Prizes this
    /// player took during their last turn (Count `PrizesTakenLastTurn`, set in `next_turn`)
    pub prize_mark: u8,
    pub prize_last: u8,
    // ---- R5 P2 ----
    /// [P2, F38] counters each Checkup while Poisoned (0 = the normal 1); a new Poisoning replaces it
    pub poison_n: u8,
    /// [P2, F53] turn a once-per-turn ToolReflip was used
    pub reflip_turn: u16,
    /// [P2, F36] team shield (C.O.D.E.: Protect) during turn `team_shield_turn`: the Shield at `team_shield_ref`,
    /// set by the Pokémon `team_shield_uid`
    pub team_shield_turn: u16,
    pub team_shield_ref: EffRef,
    pub team_shield_uid: u8,
    // ---- R5 P3 ----
    /// during this turn number my Pokémon matching the AttackLockNext effect at `team_lock_ref` can't attack (F42)
    pub team_lock_turn: u16,
    pub team_lock_ref: EffRef,
    /// during this turn number my Active matching the RetreatLockNext effect at `ret_lock_ref` can't retreat
    pub ret_lock_turn: u16,
    pub ret_lock_ref: EffRef,
    /// can't play Supporter cards from hand during this turn number (OppSupporterLock, F42)
    pub supporter_lock_turn: u16,
    /// my pending delayed effects (F42)
    pub delayed: [DelayRec; MAX_DELAYED],
    pub n_delayed: u8,
    // ---- R5 P4 ----
    /// F49: bit k = Prize k (`prizes.c[k]`) is face up (both players know it)
    pub prize_up: u8,
    // ---- R5 P5 ----
    // ---- FINAL A ----
    /// [Final A] my Active's Confusion places this many counters on tails (0 = the normal 3; Lanturn)
    pub conf_n: u8,
    /// [Final A] DefenderKoPrizeNext (Ribombee): during turn `dkp_turn[k]` (my next turn), if the opponent's
    /// Pokémon `dkp_uid[k]` (the Defending Pokémon, marked with `dly_turn`) is Knocked Out, `dkp_n[k]` more
    /// Prizes. Two records (k = (turn / 2) & 1): the one due now and the one a Pollen used this turn adds.
    pub dkp_turn: [u16; 2],
    pub dkp_uid: [u8; 2],
    pub dkp_n: [u8; 2],
    // ---- FINAL B ----
    /// [Final B] what this player knows of the OPPONENT's hidden cards (PeekOppTop, a reorder of their top
    /// cards, LookPrize): `peek_n` deck positions `peek_lo..peek_lo + peek_n` (from the bottom, the deck's
    /// index order) hold `peek_c[..peek_n]`; Prize position k holds `pz_c[k]` if bit k of `pz_seen`. Read
    /// by `Game::fixed_hidden` only while the ids still match (a change nobody tracked drops the knowledge).
    pub peek_n: u8,
    pub peek_lo: u8,
    pub peek_c: [u16; MAX_PEEK],
    pub pz_seen: u8,
    pub pz_c: [u16; 6],
}

/// [Final B] most of the opponent's deck cards a player keeps track of (PeekOppTop)
pub const MAX_PEEK: usize = 8;

pub const MAX_SEEN: usize = 48;

/// "During this turn, attacks do N more damage…" effects.
#[derive(Clone, Copy, Debug, Default)]
pub struct Bonus {
    pub amount: u16,
    pub vs_ex: bool,
    pub etype: u8, // 255 = any
    pub no_rule_box: bool,
}

impl Player {
    pub const fn new() -> Player {
        Player {
            deck: Zone::new(),
            hand: Zone::new(),
            discard: Zone::new(),
            prizes: Zone::new(),
            slots: [Slot::EMPTY; MAX_SLOTS],
            n: 0,
            need_active: false,
            status: 0,
            attached: false,
            supporter: false,
            retreated: false,
            stadium_played: false,
            ko_flag: false,
            ko_last_turn: false,
            ko_cards: [NONE; MAX_SLOTS],
            ko_last_cards: [NONE; MAX_SLOTS],
            bonuses: [Bonus { amount: 0, vs_ex: false, etype: 255, no_rule_box: false }; 4],
            n_bonus: 0,
            item_lock_turn: 0,
            groups_used: [0; 4],
            n_groups: 0,
            unlimited_uses: 0,
            supporter_card: NONE,
            next_uid: 0,
            last_atk_uid: 0,
            last_atk_card: NONE,
            last_atk_idx: 0,
            last_atk_turn: 0,
            evolve_lock_turn: 0,
            stadium_lock_turn: 0,
            prize_bonus: 0,
            prize_bonus_ref: EffRef::NONE,
            legacy_used: false,
            ko_by_atk: 0,
            ko_last_by_atk: 0,
            stadium_used: false,
            known_top: 0,
            known_bottom: 0,
            seen_c: [NONE; MAX_SEEN],
            seen_n: [0; MAX_SEEN],
            n_seen: 0,
            known_hand: Zone::new(),
            team_red_turn: 0,
            team_red_amt: 0,
            team_red_ref: EffRef::NONE,
            attacks_done: 0,
            e_boost: EffRef::NONE,
            e_more: false,
            last_atk_def: NONE,
            clock_uid: 0,
            clock_card: NONE,
            clock_idx: 0,
            clock_turn: 0,
            trainer_coin_turn: 0,
            // ---- R5 P1 ----
            prize_mark: 6,
            prize_last: 0,
            // ---- R5 P2 ----
            poison_n: 0,
            reflip_turn: 0,
            team_shield_turn: 0,
            team_shield_ref: EffRef::NONE,
            team_shield_uid: 0,
            // ---- R5 P3 ----
            team_lock_turn: 0,
            team_lock_ref: EffRef::NONE,
            ret_lock_turn: 0,
            ret_lock_ref: EffRef::NONE,
            supporter_lock_turn: 0,
            delayed: [DelayRec::NONE; MAX_DELAYED],
            n_delayed: 0,
            // ---- R5 P4 ----
            prize_up: 0,
            // ---- R5 P5 ----
            // ---- FINAL A ----
            conf_n: 0,
            dkp_turn: [0; 2],
            dkp_uid: [0; 2],
            dkp_n: [0; 2],
            // ---- FINAL B ----
            peek_n: 0,
            peek_lo: 0,
            peek_c: [0; MAX_PEEK],
            pz_seen: 0,
            pz_c: [0; 6],
        }
    }
    /// Most copies of card `c` ever public at once (F29).
    pub fn seen(&self, c: u16) -> u8 {
        self.seen_c[..self.n_seen as usize].iter().position(|&x| x == c).map_or(0, |i| self.seen_n[i])
    }
    #[inline]
    pub fn bench(&self) -> &[Slot] {
        &self.slots[1..self.n as usize]
    }
    #[inline]
    pub fn in_play(&self) -> &[Slot] {
        &self.slots[..self.n as usize]
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    Setup(u8),
    Main,
    Promote(u8),
    Choose(u8),
    Over,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum After {
    Checkup,
    NextTurn,
    /// a KO happened mid-turn (ability/trainer): go back to the main phase
    ResumeMain,
    /// after the first attack: a second attack may follow (Festival Lead, F22), else Checkup
    SecondAttack,
}

/// What kind of decision the chooser faces (FEATURES.md F10). Every multi-card or
/// multi-target decision is a sequence of single picks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum ChoiceKind {
    /// a card from zone `zone` of player `who`              -> Action::Pick(card id) / StopPick
    PickCard,
    /// a Pokémon (sides / bench-only / per-effect rules)     -> Action::PickSlot(side<<4 | slot) / StopPick
    PickSlot,
    /// a card attached to slot `ctx_slot` of player `who`    -> Action::Pick(card id) / StopPick
    PickEnergy,
    /// "you may"                                             -> Action::PickOpt(0 = no | 1 = yes)
    YesNo,
    /// a number lo ..= lo + n_opts - 1                       -> Action::PickOpt(k) means lo + k
    PickAmount,
    /// one of `n_opts` options                               -> Action::PickOpt(i)
    PickOpt,
}

/// Why the choice was opened: an effect (read through `Choice.eff`) or an engine rule.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Purpose {
    /// the effect at `Choice.eff` (step `Choice.step`) decides what a pick does
    Effect,
    /// retreat cost payment: `left` = units still owed, `aux` = Bench slot to switch in
    RetreatPay,
    /// a Trainer's "discard n cards from your hand" cost; then the Trainer resolves
    TrainerCost,
    /// mulligan bonus: "may draw up to that many"; `aux` = player
    MulliganDraw,
    /// "you may" before running the effect list on top of the resume stack (OnBench / OnEvolve
    /// abilities, optional on_attach energy); `aux` = 1 if the ability's group must be recorded on yes
    RunYesNo,
    /// recipient of the card in `Choice.pending` (Dst::AttachChosen)
    AttachRecipient,
    /// the Bench is over its size (F27): the chooser discards 1 of its Benched Pokémon
    BenchDiscard,
    // ---- R5 P1 ----
    // ---- R5 P2 ----
    // ---- R5 P3 ----
    // ---- R5 P4 ----
    // ---- R5 P5 ----
    // ---- FINAL C ----
    /// a "you may" PassiveKoTo (Huntail Diver's Catch): the KO'd Pokémon's cards in `Game.koto` (now in the
    /// discard pile) go to the owner's hand instead (Yes)
    KoToYes,
    /// a Pokémon of the chooser (`ctx_slot`) has 2 Pokémon Tools but may have only 1 (Multi Adapter went away):
    /// PickOpt 0 / 1 = discard `tool` / `tool2`
    ToolExcess,
}

/// Pointer to an immutable effect in the Pool: `list` 0 trainer effects, 1 ability,
/// 2 on_attach, 3 + i attack i.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EffRef {
    pub card: u16,
    pub list: u8,
    pub idx: u8,
}
impl EffRef {
    pub const NONE: EffRef = EffRef { card: NONE, list: 0, idx: 0 };
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Choice {
    pub kind: ChoiceKind,
    pub purpose: Purpose,
    /// PickCard: where to look (relative to `who`)
    pub zone: Src,
    pub dest: Dst,
    pub eff: EffRef,
    /// multi-step effects: which step this pick is
    pub step: u8,
    /// player whose zones / Pokémon the pick reads (PickCard, PickEnergy)
    pub who: u8,
    pub look: u8,
    /// picks (or units) still allowed / owed
    pub left: u8,
    /// StopPick is illegal while `picked < min` (and a candidate remains)
    pub min: u8,
    pub picked: u8,
    /// PickSlot: bit0 = chooser's own side, bit1 = chooser's opponent
    pub sides: u8,
    /// PickSlot: 0 = Active allowed, 1 = Bench only; PickAmount: low bound
    pub lo: u8,
    /// PickOpt / PickAmount: number of options
    pub n_opts: u8,
    /// card waiting for its recipient (AttachChosen)
    pub pending: u16,
    /// PickEnergy: slot whose attached cards are picked; effects: their target slot
    pub ctx_slot: u8,
    /// purpose-specific value
    pub aux: u8,
    /// Search with `alt`: picks counted toward the alt pool (F11)
    pub picked_alt: u8,
    /// multi-step effects: a card picked earlier that is still in place (MoveEnergy)
    pub cardx: u16,
}

impl Choice {
    pub const EMPTY: Choice = Choice {
        kind: ChoiceKind::PickCard,
        purpose: Purpose::Effect,
        zone: Src::Deck,
        dest: Dst::Hand,
        eff: EffRef::NONE,
        step: 0,
        who: 0,
        look: 0,
        left: 0,
        min: 0,
        picked: 0,
        sides: 0,
        lo: 0,
        n_opts: 0,
        pending: NONE,
        ctx_slot: 0,
        aux: 0,
        picked_alt: 0,
        cardx: NONE,
    };
}

/// Where to continue a card's effect list after a choice finishes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Resume {
    pub card: u16, // NONE = nothing to resume
    pub list: u8,  // 0 trainer effects, 1 ability, 2 on_attach, 3+i attack i
    pub idx: u8,
    pub target: u8,
    pub player: u8,
    /// [R5] the list ends before this index (0 = at its end): `ByOpp` (F46) / `Optional.else`
    pub end: u8,
}
impl Resume {
    pub const NONE: Resume = Resume { card: NONE, list: 0, idx: 0, target: 0, player: 0, end: 0 };
}

/// attack flags (AttackCtx.flags)
pub mod af {
    pub const NO_WEAK: u8 = 1;
    pub const NO_RES: u8 = 2;
    pub const IGNORE_FX: u8 = 4;
    pub const FAIL: u8 = 8;
    /// not affected by any effects on any target (DamageMulti `ignore_fx_all`)
    pub const IGNORE_FX_ALL: u8 = 16;
}

/// AttackCtx.target: the attack's damage has no target (ToTarget found none)
pub const NO_TARGET: u8 = 255;
pub const MAX_PEND: usize = 6;

/// A resumable attack (FEATURES.md F17): pass 0 = before damage, pass 1 = side effects.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AttackCtx {
    pub active: bool,
    /// card whose AttackDef is used and attack index
    pub card: u16,
    pub atk: u8,
    pub pass: u8,
    /// next effect index to process
    pub idx: u8,
    pub flags: u8,
    pub dmg: i32,
    /// effect i is on iff bit i is set (an attack has at most 64 effects: load error above, F30 b)
    pub on: u64,
    // ---- round 3 ----
    /// the opponent's slot the main damage goes to (ToTarget; default the Active) or NO_TARGET
    pub target: u8,
    /// the Attacking Pokémon: Slot.uid and top card
    pub uid: u8,
    pub attacker: u16,
    /// Boomerang Energy discarded by this attack from the attacker (F23)
    pub boomer: [u16; 2],
    pub n_boomer: u8,
    /// opponent's Pokémon damaged by this attack (F24): uid | 0x100 if it was the Active
    pub pend: [u16; MAX_PEND],
    pub n_pend: u8,
    /// pass 2 (on-damaged triggers): record and trigger source being resolved
    pub pidx: u8,
    pub psrc: u8,
    // ---- round 5: each package adds its AttackCtx fields below its anchor (and in `AttackCtx::NONE`) ----
    // ---- R5 P1 ----
    // ---- R5 P2 ----
    /// [P2, F37] final damage (/ 10, saturating) done to each `pend` record's Pokémon
    pub pend_amt: [u8; MAX_PEND],
    /// [P2, F37] damage done to the opponent's Active by this attack (HealSelf from_damage)
    pub dealt_active: u16,
    /// [P2, F37] a hit of this attack left its target at damage >= HP (KoByThisAttack)
    pub ko_hit: bool,
    /// [P2, F37] the last DamageAttacker placed counters (DiscardSource)
    pub x_placed: bool,
    /// [P2, F53] coins flipped in pass 0; a pass-0 effect other than a scaler ran (no re-flip then)
    pub flips: u8,
    pub no_reflip: bool,
    // ---- R5 P3 ----
    // ---- R5 P4 ----
    // ---- R5 P5 ----
    // ---- FINAL A ----
    /// [Final A, F53 v2] Backtrack Badge coin buffer: `cb` bit i = coin i (1 = heads), `cb_n` coins (≤ 64 are
    /// stored), `cb_pos` the next one to replay; `cb_mode`: 0 = off (live coins), 1 = record (the probe's dry
    /// run), 2 = replay (the player kept the shown coins)
    pub cb: u64,
    pub cb_n: u8,
    pub cb_pos: u8,
    pub cb_mode: u8,
    /// [Final A] per pass: the coin batch that was offered ends before this effect index (no second offer)
    pub rf_end: [u8; 2],
    /// [Final A] dry run only: stop the interpreter before this effect index (0 = no stop)
    pub stop: u8,
}
impl AttackCtx {
    pub const NONE: AttackCtx = AttackCtx {
        active: false,
        card: NONE,
        atk: 0,
        pass: 0,
        idx: 0,
        flags: 0,
        dmg: 0,
        on: u64::MAX,
        target: 0,
        uid: 0,
        attacker: NONE,
        boomer: [NONE; 2],
        n_boomer: 0,
        pend: [0; MAX_PEND],
        n_pend: 0,
        pidx: 0,
        psrc: 0,
        // ---- R5 P1 ----
        // ---- R5 P2 ----
        pend_amt: [0; MAX_PEND],
        dealt_active: 0,
        ko_hit: false,
        x_placed: false,
        flips: 0,
        no_reflip: false,
        // ---- R5 P3 ----
        // ---- R5 P4 ----
        // ---- R5 P5 ----
        // ---- FINAL A ----
        cb: 0,
        cb_n: 0,
        cb_pos: 0,
        cb_mode: 0,
        rf_end: [0; 2],
        stop: 0,
    };
}

/// [Final B] 12 (was 8): `Search{dest: Reveal}` holds the revealed hand cards (Weaponized Swords: up to 11)
pub const MAX_HOLD: usize = 12;
/// paused effect lists (a ByOpp / Optional-else block inside a paused list needs a third, R5 P4)
pub const MAX_RESUME: usize = 3;

/// [R5 P4] Positions of a player's hand / deck / Prizes an observer knows (bit i = position i): `determinize`
/// and `determinize_with` keep them (`Game::fixed_hidden`, F56 / F49).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Fixed {
    pub hand: u64,
    pub deck: u64,
    pub prizes: u8,
}

#[derive(Clone, Copy)]
pub struct Game {
    pub p: [Player; 2],
    pub turn: u16, // global turn counter, 1 = first player's first turn
    pub cur: u8,
    pub first: u8,
    pub phase: Phase,
    pub winner: u8,
    pub rng: Rng,
    pub choice: Choice,
    /// effect lists paused by a choice (innermost last)
    pub resume: [Resume; MAX_RESUME],
    pub n_resume: u8,
    pub atk: AttackCtx,
    /// registers (reset when a card / ability / attack starts resolving):
    /// Sel = slot codes chosen (side<<4 | slot, side 0 = the resolving player), X = last count
    pub sel: [u8; 4],
    pub n_sel: u8,
    pub x: u8,
    /// cards held out of their zone until the choice closes (Dst::Top / Bottom, AccelFromTop); owner = choice.who
    pub hold: [u16; MAX_HOLD],
    pub n_hold: u8,
    /// the Trainer being played (out of hand, not yet in the discard pile), owner = cur
    pub in_flight: u16,
    /// mulligan bonus draws still to be decided, per player
    pub mull_pend: [u8; 2],
    pub after: After,
    pub max_turns: u16,
    pub stadium: u16,
    pub stadium_owner: u8,
    pub last_coin: bool,
    // ---- round 2 ----
    /// types of the cards picked by searches of the resolving card / ability / attack (`ctypes`: this choice)
    pub ptypes: u16,
    pub ctypes: u16,
    /// extra Prizes per opponent's Pokémon KO'd by damage from the current attack (F07)
    pub atk_extra_prize: u8,
    /// an `EndTurn` effect resolved: the turn ends once the effect list is done (F16)
    pub end_turn_pending: bool,
    /// maintain the F29 public-information fields (`Player.seen_*`, `known_hand`)
    pub track_info: bool,
    // ---- round 3 ----
    /// multi-target picks of the resolving effect: hits per opponent slot (DamageMulti, MultiplyCounters)
    pub mhits: [u8; MAX_SLOTS],
    /// a second attack this turn is allowed and nothing else (Festival Lead, F22)
    pub attack_only: bool,
    /// end-of-turn effects in progress (F23): 0 = idle, 1 + slot = next slot to process
    pub eot: u8,
    // ---- round 4 ----
    /// CopyAttack (F25): the cards whose attacks may be copied (the PickOpt options are their attacks)
    pub copy_src: [u16; MAX_COPY_SRC],
    pub n_copy_src: u8,
    /// the CopyAttack is "you may" (the last option declines)
    pub copy_optional: bool,
    /// the player who played the last Stadium that left play: discards first when both Benches shrink (F27)
    pub bench_first: u8,
    /// 1 + uid of the current player's Pokémon that last moved from the Active Spot to the Bench (OnToBench), 0 = none
    pub down_uid: u8,
    /// 1 + uid of the current player's Pokémon that last moved from the Bench to the Active Spot (OnToActive)
    pub up_uid: u8,
    // ---- round 5 ----
    /// [P0] the slot of the effect's own Pokémon for the list resolving now (the attacker in an attack, the
    /// ability's Pokémon, a Trainer's target): read by F31 `SelfMatch` / `type_attached` and F32 `where: Self`
    pub fx_self: u8,
    // each package adds its Game fields below its anchor (and in `Game::new`)
    // ---- R5 P1 ----
    // ---- R5 P2 ----
    // ---- R5 P3 ----
    /// event triggers waiting to resolve (F43), FIFO
    pub trigq: [TrigRec; MAX_TRIG],
    pub n_trig: u8,
    /// the Pokémon of the event being resolved (F43 `Event*` ops): side (absolute player) and slot
    pub ev_side: u8,
    pub ev_slot: u8,
    // ---- R5 P4 ----
    /// [P4] F57b: fingerprint of each player's `update_info` inputs (public cards, known hand, hand) at the last
    /// update; `update_info` skips a player whose inputs are unchanged
    pub info_fp: [u64; 2],
    // ---- R5 P5 ----
    /// [P5] F51 rule fix: a Special Energy with `on_attach` attached from hand by an effect (card, NONE = none),
    /// its holder (Slot.uid) and the player; its `on_attach` runs once the effect list is done
    pub onattach_card: u16,
    pub onattach_uid: u8,
    pub onattach_p: u8,
    /// [P5] F45: bit s = my slot s was healed by the last HealAll (`ESlot::SelAll`)
    pub heal_mask: u16,
    // ---- FINAL C ----
    /// a "you may" PassiveKoTo (Huntail) waiting for its owner's answer (`next_promote` asks): the cards that
    /// went to `koto_p`'s discard pile, in groups (one per KO'd Pokémon) ending at `koto_end[g]`
    pub koto: [u16; MAX_KOTO],
    pub koto_end: [u8; MAX_KOTO_G],
    pub koto_ng: u8,
    pub koto_p: u8,
}

/// [FINAL C] `Game.koto` capacity (cards / KO'd Pokémon); more go to the discard pile as usual
pub const MAX_KOTO: usize = 12;
pub const MAX_KOTO_G: usize = 3;

pub const MAX_COPY_SRC: usize = 10;
/// Action::Attack codes >= this are Memory Helix attacks: ATK_BENCH | bench slot << 3 | attack (F25)
pub const ATK_BENCH: u8 = 0x80;
/// Action::Attack codes in ATK_PREV..ATK_BENCH: an attack of an Evolution card under the Active
/// (Memory Dive): ATK_PREV | stack index << 3 | attack
pub const ATK_PREV: u8 = 0x40;
/// [R5 P3] Action::Attack codes ATK_TOOL | j: attack j of the Active's Pokémon Tool (F47; stack index 7 of the
/// ATK_PREV range is never used, a stack has 3 cards)
pub const ATK_TOOL: u8 = 0x78;

/// [R5 P3] Slot.lk_bits (F42 / F43): locks on the Defending Pokémon during the opponent's next turn
pub mod lk {
    /// it can't attack
    pub const ATTACK: u8 = 1;
    /// its attacks need heads (`SMOKE2`: 2 heads), else they do nothing
    pub const SMOKE: u8 = 2;
    pub const SMOKE2: u8 = 4;
    /// Energy can't be attached to it from hand
    pub const NO_ATTACH: u8 = 8;
    /// attaching Energy from hand to it ends its owner's turn
    pub const END_ON_ATTACH: u8 = 16;
    /// attaching Energy from hand to it puts `Slot.trap_n` damage counters on it
    pub const TRAP: u8 = 32;
}

/// [R5 P3] event codes of the trigger queue (F43, `TrigRec.ev`)
pub mod ev {
    /// an Energy card attached from hand (Action::Attach)
    pub const ATTACH: u8 = 1;
    /// a Pokémon played from hand to evolve (Action::Evolve)
    pub const EVOLVE: u8 = 2;
    /// the turn player's Active moved to the Bench (event Pokémon = the one that moved)
    pub const TO_BENCH: u8 = 3;
    /// a Benched Pokémon of the turn player moved to the Active Spot (event Pokémon = the new Active)
    pub const MOVED_UP: u8 = 4;
    // ---- FINAL C ----
    /// a card with a `MilledByOpp` ability was discarded from its owner's deck by the turn player's effect
    /// (`TrigRec.card` = that card, `owner` = its owner; no Pokémon in play)
    pub const MILLED: u8 = 5;
}

pub const MAX_DELAYED: usize = 3;
/// [R5 P3] `Game.eot` while delayed effects (F42) are resolving at the end of the turn
pub const EOT_DELAYED: u8 = 255;
pub const MAX_TRIG: usize = 6;

/// [R5 P3] A pending delayed effect (F42): the effects `card`/`list` from `idx` to the end of the list run
/// for the owner at `when` (`cards::DelayWhen` as u8) after turn `turn`; `uid` = the Defending Pokémon
/// (`def`) it is keyed to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DelayRec {
    pub card: u16,
    pub list: u8,
    pub idx: u8,
    pub turn: u16,
    pub when: u8,
    pub def: bool,
    pub uid: u8,
}
impl DelayRec {
    pub const NONE: DelayRec = DelayRec { card: NONE, list: 0, idx: 0, turn: 0, when: 0, def: false, uid: 0 };
}

/// [R5 P3] A queued event trigger (F43): the ability of `owner`'s Pokémon `uid` (card `card`) fires for the
/// event `ev` (`ev::*`) on player `ev_side`'s Pokémon `ev_uid`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TrigRec {
    pub card: u16,
    pub owner: u8,
    pub uid: u8,
    pub ev: u8,
    pub ev_side: u8,
    pub ev_uid: u8,
}
impl TrigRec {
    pub const NONE: TrigRec = TrigRec { card: NONE, owner: 0, uid: 0, ev: 0, ev_side: 0, ev_uid: 0 };
}

/// Every decision in the game is one of these. Hand indices refer to the
/// hand at the time `legal()` was called.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Action {
    SetupActive(u8),
    SetupBench(u8),
    SetupDone,
    PlayBasic(u8),
    Evolve(u8, u8),
    Attach(u8, u8),
    Trainer(u8, u8),
    Ability(u8),
    /// use the ability of the Pokémon card in hand at this index (`Trigger::InHand`, Talonflame ex)
    HandAbility(u8),
    Retreat(u8),
    Attack(u8),
    EndTurn,
    Promote(u8),
    Pick(u16),
    StopPick,
    /// a Pokémon: side<<4 | slot, side 0 = the chooser's own
    PickSlot(u8),
    /// YesNo (0 no, 1 yes), PickAmount (lo + k), PickOpt (index)
    PickOpt(u8),
    /// use the Stadium in play's once-per-turn action (F16)
    StadiumAct,
    /// [R5 P5] discard my fossil (an Item played as a Pokémon, F48) in this slot from play: no Prizes
    DiscardFossil(u8),
}


pub const MAX_ACTIONS: usize = 256;

pub struct ActList {
    pub n: usize,
    pub a: [Action; MAX_ACTIONS],
}

impl ActList {
    pub fn new() -> Self {
        ActList { n: 0, a: [Action::EndTurn; MAX_ACTIONS] }
    }
    #[inline]
    pub fn clear(&mut self) {
        self.n = 0;
    }
    #[inline]
    pub fn push(&mut self, a: Action) {
        if self.n < MAX_ACTIONS {
            self.a[self.n] = a;
            self.n += 1;
        }
    }
    #[inline]
    pub fn as_slice(&self) -> &[Action] {
        &self.a[..self.n]
    }
}

impl Default for ActList {
    fn default() -> Self {
        Self::new()
    }
}

// ======================================================================== R5 P1: bindings API (F57a)

/// Pokémon slots per player (the Active + the largest Bench), for bindings.
pub const N_SLOTS: usize = MAX_SLOTS;
/// The normal Bench size, for bindings.
pub const BENCH_SIZE: usize = BENCH;

impl Phase {
    /// (kind, player): Setup 0, Main 1, Promote 2, Choose 3, Over 4; the player is 0 for Main / Over.
    /// Unique per phase.
    pub fn index(&self) -> (u8, u8) {
        match *self {
            Phase::Setup(q) => (0, q),
            Phase::Main => (1, 0),
            Phase::Promote(q) => (2, q),
            Phase::Choose(q) => (3, q),
            Phase::Over => (4, 0),
        }
    }
}

/// `Action::parts` verb ids, in table order (stable: append only).
pub const VERBS: [&str; 19] = [
    "SetupActive", "SetupBench", "SetupDone", "PlayBasic", "Evolve", "Attach", "Trainer", "Ability", "HandAbility", "Retreat", "Attack", "EndTurn", "Promote", "Pick", "StopPick", "PickSlot",
    "PickOpt", "StadiumAct", "DiscardFossil",
];

impl Action {
    /// A stable (verb id, source, target) form (verb ids: `VERBS`). Exhaustive on purpose: a new
    /// variant without an id does not compile.
    pub fn parts(&self) -> (u8, u16, u16) {
        match *self {
            Action::SetupActive(h) => (0, h as u16, 0),
            Action::SetupBench(h) => (1, h as u16, 0),
            Action::SetupDone => (2, 0, 0),
            Action::PlayBasic(h) => (3, h as u16, 0),
            Action::Evolve(h, s) => (4, h as u16, s as u16),
            Action::Attach(h, s) => (5, h as u16, s as u16),
            Action::Trainer(h, t) => (6, h as u16, t as u16),
            Action::Ability(s) => (7, s as u16, 0),
            Action::HandAbility(h) => (8, h as u16, 0),
            Action::Retreat(s) => (9, s as u16, 0),
            Action::Attack(i) => (10, i as u16, 0),
            Action::EndTurn => (11, 0, 0),
            Action::Promote(s) => (12, s as u16, 0),
            Action::Pick(c) => (13, c, 0),
            Action::StopPick => (14, 0, 0),
            Action::PickSlot(x) => (15, 0, x as u16),
            Action::PickOpt(k) => (16, k as u16, 0),
            Action::StadiumAct => (17, 0, 0),
            Action::DiscardFossil(s) => (18, s as u16, 0),
        }
    }

    /// The inverse of `parts` (None for an unknown verb id or out-of-range parts).
    pub fn from_parts(verb: u8, src: u16, tgt: u16) -> Option<Action> {
        let b = |x: u16| u8::try_from(x).ok();
        Some(match verb {
            0 => Action::SetupActive(b(src)?),
            1 => Action::SetupBench(b(src)?),
            2 => Action::SetupDone,
            3 => Action::PlayBasic(b(src)?),
            4 => Action::Evolve(b(src)?, b(tgt)?),
            5 => Action::Attach(b(src)?, b(tgt)?),
            6 => Action::Trainer(b(src)?, b(tgt)?),
            7 => Action::Ability(b(src)?),
            8 => Action::HandAbility(b(src)?),
            9 => Action::Retreat(b(src)?),
            10 => Action::Attack(b(src)?),
            11 => Action::EndTurn,
            12 => Action::Promote(b(src)?),
            13 => Action::Pick(src),
            14 => Action::StopPick,
            15 => Action::PickSlot(b(tgt)?),
            16 => Action::PickOpt(b(src)?),
            17 => Action::StadiumAct,
            18 => Action::DiscardFossil(b(src)?),
            _ => return None,
        })
    }

    /// `Trainer(h, t)` decoded: (target slot bits `t & 31`, mode `t >> 5`). The slot's side depends on
    /// the card's target kind (`Game::trainer_target` resolves it).
    pub fn trainer_target(&self) -> Option<(u8, u8)> {
        match *self {
            Action::Trainer(_, t) => Some((t & 31, t >> 5)),
            _ => None,
        }
    }
}

impl Game {
    /// `Trainer(h, t)` of the current player: Some((side, slot, mode)), side 0 = own, 1 = the opponent's
    /// (as in `PickSlot`); (NO_TARGET, NO_TARGET, mode) for a Trainer without a target.
    pub fn trainer_target(&self, pool: &crate::cards::Pool, a: Action) -> Option<(u8, u8, u8)> {
        use crate::cards::Target;
        let Action::Trainer(h, t) = a else { return None };
        let c = *self.p[self.cur as usize].hand.as_slice().get(h as usize)?;
        let d = pool.card(c);
        let mode = t >> 5;
        let tk = if d.modes.is_empty() { d.target } else { d.mode_targets.get(mode as usize).copied().unwrap_or(Target::None) };
        Some(match tk {
            Target::None => (NO_TARGET, NO_TARGET, mode),
            Target::OppBench | Target::OppWithEnergy | Target::OppToolOrSpecial => (1, t & 31, mode),
            _ => (0, t & 31, mode),
        })
    }
}
