# Review B: data/effects/pokemon/batch3.json, batch4.json, batch5.json

I checked the 138 tournament Pokémon (46 per batch) against the printed text in `data/effects/todo/batch{3,4,5}.json`. I also checked the semantics in `src/cards.rs` and `src/engine.rs` (attack passes, `attack_damage`, `feasible`, `apply_effect`, `attack_pass1`, `fx_blocked`, `CopyAttack` / `EvolveFromDeck` / `PassiveUseBenchAttacks`).

| | count |
|---|---|
| Cards reviewed | 138 |
| CORRECT | 129 |
| WRONG | 9 |
| Stronger than printed | 0 (Pawmot is borderline: its Paralysis is forced, but so is its 60 self-damage) |
| Correct encodings with wrong behaviour because of the engine | 2 (Cynthia's Roserade, Lilligant: see "Engine issues") |
| Plain `Gust` inside an attack | **none** (only `Gust` in OnEvolve abilities: Hariyama me1-73 and Hop's Dubwool sv9-136, which work) |
| Outdated `approx` notes (the op now exists) | 6 (N's Zoroark ex, Mew ex, TR Mimikyu, Ethan's Sudowoodo, Zoroark, Dwebble) |

Note: EFFECTS.md "Not yet in the language" still lists copying attacks and evolving from the deck. The engine now has
`CopyAttack{from: OwnBench|OppActive|OppInPlay|MillTop|OppTop, filter, optional}`, `PassiveUseBenchAttacks{filter}`,
`EvolveFromDeck{target: Self|Sel|Choose, ...}` and `Devolve` (cards.rs, round 4). The doc should be updated.

---

## WRONG cards

### sv8pt5-54 Bloodmoon Ursaluna: Battle-Hardened
The card says "you may attach **up to 2** Basic Fighting Energy cards from your hand to this Pokémon".
The encoding uses two `AttachFromHand`. Each opens a pick with min 1, so after answering Yes the player is forced to attach 2 whenever 2 are in hand. They can't choose to attach only 1.
Replacement (`Attach` has min 0, which gives "up to"; `where: Self` is the benched Ursaluna):
```json
"sv8pt5-54": {"ability": {"trigger": "OnBench", "effects": [
  {"op": "Attach", "from": "Hand", "n": 2, "filter": {"kind": "BasicEnergy", "type": "Fighting"}, "to": {"where": "Self"}}
]}, "attacks": {"Mad Bite": {"effects": [{"op": "PerOppCounter", "per": 30}]}}}
```

### me55-66 Mew ex: Memory Helix / Teleportation Burst
1. Teleportation Burst says "You **may** switch this Pokémon with 1 of your Benched Pokémon". `SwitchSelf` in an attack is mandatory (open_slot min 1). Buneary's Run Around correctly uses a bare `SwitchSelf` because its switch is mandatory.
2. Memory Helix is encoded as an empty passive with an approx note, but `PassiveUseBenchAttacks` now exists (engine.rs Memory Helix F25: the Active uses the Bench's attacks and pays their cost).
```json
"me55-66": {"ability": {"trigger": "Passive", "effects": [{"op": "PassiveUseBenchAttacks"}]},
 "attacks": {"Teleportation Burst": {"effects": [{"op": "Optional", "n": 1}, {"op": "SwitchSelf"}]}}}
```

### me2-34 Pawmot: Voltaic Fist
The card says "You **may** have this Pokémon also do 60 damage to itself and make your opponent's Active Pokémon Paralyzed."
The encoding forces both the 60 self-damage and the Paralysis. The player's choice is missing: the effect is forced (stronger) and the cost is forced (weaker).
```json
"me2-34": {"attacks": {"Voltaic Fist": {"effects": [
  {"op": "Optional", "n": 2}, {"op": "SelfDamage", "amount": 60}, {"op": "Status", "status": "Paralyzed"}
]}}}
```

### me2pt5-111 Cynthia's Garchomp ex: Corkscrew Dive
The card says "You **may** draw cards until you have 6 cards in your hand". `DrawUntil` is mandatory, which matters for deck-out.
```json
"me2pt5-111": {"attacks": {
  "Corkscrew Dive": {"effects": [{"op": "Optional", "n": 1}, {"op": "DrawUntil", "n": 6}]},
  "Draconic Buster": {"effects": [{"op": "DiscardSelfEnergy", "n": 255}]}}}
```

### me2pt5-137 N's Zoroark ex: Night Joker
The approx note ("copying not supported; does nothing") is outdated. `CopyAttack` with `from: OwnBench` now exists. The Trade ability is correct.
```json
"me2pt5-137": {"ability": {"trigger": "Activated", "effects": [
  {"op": "Require", "cond": {"c": "HandHas", "n": 1, "filter": {}}}, {"op": "DiscardFromHand", "n": 1}, {"op": "Draw", "n": 2}]},
 "attacks": {"Night Joker": {"effects": [{"op": "CopyAttack", "from": "OwnBench", "filter": {"owner": "N"}}]}}}
```

### me2pt5-97 Team Rocket's Mimikyu: Gemstone Mimicry
The approx note is outdated. If the opponent's Active is not Tera, nothing can be copied and the attack does nothing, which matches the printed card.
```json
"me2pt5-97": {"attacks": {"Gemstone Mimicry": {"effects": [{"op": "CopyAttack", "from": "OppActive", "filter": {"tera": true}}]}}}
```

### sv10-93 Ethan's Sudowoodo: Try to Imitate
The approx note is outdated. Use `Flip` + `SkipUnless Heads` rather than `CoinOrFail`. `CopyAttack` runs in pass 0, and `start_copy` doesn't clear FAIL, so with `CoinOrFail` a tails result would still open a pointless copy choice.
```json
"sv10-93": {"attacks": {
  "Impound": {"effects": [{"op": "OppNoRetreat"}]},
  "Try to Imitate": {"effects": [{"op": "Flip"}, {"op": "SkipUnless", "cond": {"c": "Heads"}, "n": 1}, {"op": "CopyAttack", "from": "OppActive"}]}}}
```

### rsv10pt5-62 Zoroark: Foul Play
The approx note is outdated.
```json
"rsv10pt5-62": {"attacks": {
  "Mind Jack": {"damage": 0, "effects": [{"op": "PerOppBench", "per": 30}]},
  "Foul Play": {"effects": [{"op": "CopyAttack", "from": "OppActive"}]}}}
```

### sv10-11 Dwebble: Ascension
The approx note ("search-and-evolve from deck not supported in attacks") is outdated. `EvolveFromDeck` (default `target: Self`) runs through apply_effect with target 0 = the attacker. It picks a card from the deck that evolves from it, and the deck is shuffled.
```json
"sv10-11": {"attacks": {"Ascension": {"effects": [{"op": "EvolveFromDeck"}]}}}
```

---

## Engine issues (encoding correct, behaviour wrong)

- **sv10-8 Cynthia's Roserade (Cheer On to Glory) and sv9-7 Lilligant (Sunny Day)**: `attack_damage` keeps only one `PassiveBoost` per Pokémon name (the `seen` array, commented "each ability name counts once: doesn't stack"). Neither card says "doesn't stack", so 2 Roserade should give +60 and 2 Lilligant +40. The engine gives +30 / +20 (weaker than printed). Hop's Snorlax (sv9-117), which does say "doesn't stack", is correct only because of this rule. Suggested fix: add a `no_stack: bool` field to `PassiveBoost`, dedupe only when it is set, and set it on Hop's Snorlax.

## Nits (counted as CORRECT)

- me2pt5-112 Riolu: "can't use Accelerating Stab" is encoded as `CantAttackNext`. This is equivalent because Riolu has only that attack; `LockThisAttackNext` would be more literal.
- sv8pt5-80 Dudunsparce: with an empty deck the ability can still be "used" as a no-op. This is harmless.
- `damage: 0` + `SkipUnless` + `BonusDamage` ("if …, this attack does nothing": Fan Rotom, Hop's Cramorant) is right. `attack_damage` returns 0 for base <= 0, so no +N boosts apply when the condition fails.

## CORRECT (129)

batch3: me2pt5-99 Munkidori, sv8pt5-80 Dudunsparce, sv10-10 Shaymin, sv8pt5-36 Dusclops, me2pt5-39 Psyduck, sv8pt5-163 Pecharunt ex, me2pt5-155 N's Zekrom, me1-9 Bayleef, me1-12 Celebi, sv8pt5-20 Goldeen (OppEnergyDiscard in an attack targets the Active through apply_effect target 0), sv7-57 Slowpoke, me2pt5-287 Marnie's Grimmsnarl ex, sv10-51 TR Articuno (PassivePreventEffectsAll is attack-only), me2pt5-171 Fan Rotom, me1-86 Mega Absol ex, sv6-126 Applin, me2pt5-105 Lunatone, me2pt5-126 TR Murkrow, me5-34 Banette, me5-6 Sinistcha, me2pt5-112 Riolu, me3-21 Mega Starmie ex, sv5-68 Bronzor, sv10-8 Cynthia's Roserade (see engine issue), me2-68 Toxtricity, sv8-57 Pikachu ex, me5-65 Mega Excadrill ex, me3-55 Mega Skarmory ex, sv5-113 Beldum, me5-67 Trumbeak, me3-43 Barbaracle, zsv10pt5-70 Haxorus, sv8pt5-6 Leafeon ex, sv6-57 Frogadier, sv10-33 Ethan's Quilava (Ethan's Adventure is the only Ethan's Trainer), rsv10pt5-45 Jellicent ex, me2pt5-98 Spectrier, me2-60 Carvanha, sv9-7 Lilligant (see engine issue), sv8pt5-45 Fezandipiti, sv8-130 Archaludon ex, sv6-85 Chimecho, sv10-137 Marnie's Morpeko, me4-22 Mega Greninja ex, me2pt5-10 Mega Meganium ex.

batch4: me2pt5-16 Budew, sv8-76 Latias ex, sv6-25 Teal Mask Ogerpon ex, sv6-64 Wellspring Mask Ogerpon ex, sv8pt5-79 Dunsparce, me1-56 Alakazam, me1-10 Meganium, sv8pt5-11 Hydrapple ex, sv6-15 Thwackey, sv6pt5-47 Kyurem, sv10-12 Crustle, me2-84 Mega Lopunny ex, sv6-39 Chi-Yu, sv8pt5-43 Flutter Mane, me5-41 Annihilape, me5-33 Shuppet, me5-5 Poltchageist, me1-77 Mega Lucario ex, me1-73 Hariyama, rsv10pt5-44 Frillish, me2-67 Toxel, sv6-82 Alakazam, me5-46 Drilbur, sv8pt5-169 Terapagos ex, me2pt5-162 TR Kangaskhan ex, sv10-82 TR Wobbuffet, me5-66 Pikipek, me3-42 Binacle, sv9-117 Hop's Snorlax, sv8pt5-14 Flareon ex, sv6-56 Froakie, sv10-32 Ethan's Cyndaquil, rsv10pt5-40 Cofagrigus, me2pt5-177 Hop's Cramorant, me2-3 Vileplume, sv9-136 Hop's Dubwool, sv8-83 Cofagrigus, sv8-116 Koraidon, sv6-52 Glalie, me2pt5-96 Hop's Trevenant, me2-41 Mega Diancie ex.

batch5: me2pt5-159 Drakloak, me1-104 Mega Kangaskhan ex, sv8pt5-37 Dusknoir, me1-88 Yveltal, sv8pt5-176 Iron Leaves ex, me1-55 Kadabra, sv9-24 Blaziken ex, sv8-111 Passimian, sv5-24 Rabsca, me2pt5-154 N's Reshiram, me2pt5-8 Chikorita, me2pt5-47 Mega Froslass ex, me2-83 Buneary, sv8-87 Dedenne, sv8-100 Annihilape, sv10-154 TR Porygon2, sv8-18 Paldean Tauros, me2pt5-88 Kirlia, me2pt5-79 TR Mewtwo ex, zsv10pt5-40 Elgyem, sv8-97 Gimmighoul, sv10-23 Arboliva ex, zsv10pt5-67 Genesect ex, sv6-110 Ting-Lu, me5-35 Spiritomb, sv7-111 Raging Bolt, me1-107 Buneary, sv10-42 Blaziken, me4-21 Frogadier, sv8pt5-77 Hoothoot, sv8-86 Sylveon ex, sv6-16 Rillaboom, sv10-16 Applin, me55-102 Jirachi ex, me2-8 Genesect, me2-27 Piplup, sv9-111 Hop's Zacian ex, sv8-42 Milotic ex, sv7-51 Galvantula ex, sv6-123 Heatran, me5-31 Mega Slowbro ex, me2pt5-95 Hop's Phantump, me2-2 Gloom.
