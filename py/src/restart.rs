//! Go-Explore-style restarts (additive API): snapshot an env's game to bytes and start a new game from one.
//!
//! Snapshot format (little endian): magic "PTGS", u32 version, u32 size_of::<Game>(), u32 deck id of seat 0,
//! u32 deck id of seat 1, u64 fingerprint of each seat's decklist (FNV-1a of the deck's card ids), u64
//! FNV-1a checksum of everything before it plus the payload, then the raw `Game` bytes (a fixed-size Copy
//! struct without pointers). Bytes are only valid for the same build of the bindings (size / version /
//! checksum are checked; anything else is rejected with ValueError): store them in-process (the training
//! archive does), do not ship them between builds.
//!
//! Re-deal on restore (`redeal_unknown`): for each player q, the positions of q's deck and Prize cards that
//! NEITHER seat knows (the complement of `fixed_hidden(q, q) | fixed_hidden(1 - q, q)`, i.e. the positions
//! `Game::determinize` would re-deal from BOTH seats' views) are permuted among themselves with the new seed,
//! and the game RNG is re-seeded. Hands, known deck tops / bottoms, peeked / looked-at positions, face-up
//! Prizes and every public zone stay exactly as in the snapshot. Cards never move between players or out of
//! hand / deck / Prizes, so card counts are conserved, and the result is a position both seats' observations
//! are consistent with (each sees the same encoding: a subset of what leak_check's determinize permutes).

use ptcg::rng::Rng;
use ptcg::state::*;

pub const MAGIC: [u8; 4] = *b"PTGS";
pub const VERSION: u32 = 1;
pub const HDR: usize = 4 + 4 + 4 + 4 + 4 + 8 + 8 + 8;

pub fn fnv(h0: u64, b: &[u8]) -> u64 {
    let mut h = h0;
    for &x in b {
        h ^= x as u64;
        h = h.wrapping_mul(0x100_0000_01b3);
    }
    h
}
const FNV0: u64 = 0xcbf2_9ce4_8422_2325;

pub fn deck_fp(d: &[u16]) -> u64 {
    let mut h = FNV0;
    for &c in d {
        h = fnv(h, &c.to_le_bytes());
    }
    h
}

fn game_bytes(g: &Game) -> &[u8] {
    // SAFETY: Game is a Copy struct of plain integers / enums / arrays (no pointers or references); the
    // bytes are only checksummed and later copied back into a Game of the same build.
    unsafe { std::slice::from_raw_parts(g as *const Game as *const u8, std::mem::size_of::<Game>()) }
}

pub fn encode(g: &Game, decks: [usize; 2], fps: [u64; 2]) -> Vec<u8> {
    let gb = game_bytes(g);
    let mut v = Vec::with_capacity(HDR + gb.len());
    v.extend_from_slice(&MAGIC);
    v.extend_from_slice(&VERSION.to_le_bytes());
    v.extend_from_slice(&(gb.len() as u32).to_le_bytes());
    v.extend_from_slice(&(decks[0] as u32).to_le_bytes());
    v.extend_from_slice(&(decks[1] as u32).to_le_bytes());
    v.extend_from_slice(&fps[0].to_le_bytes());
    v.extend_from_slice(&fps[1].to_le_bytes());
    let h = fnv(fnv(FNV0, &v), gb);
    v.extend_from_slice(&h.to_le_bytes());
    v.extend_from_slice(gb);
    v
}

pub struct Decoded {
    pub g: Game,
    pub decks: [usize; 2],
    pub fps: [u64; 2],
}

fn u32_at(b: &[u8], o: usize) -> u32 {
    u32::from_le_bytes(b[o..o + 4].try_into().unwrap())
}
fn u64_at(b: &[u8], o: usize) -> u64 {
    u64::from_le_bytes(b[o..o + 8].try_into().unwrap())
}

pub fn decode(b: &[u8]) -> Result<Decoded, String> {
    let sz = std::mem::size_of::<Game>();
    if b.len() != HDR + sz || b[..4] != MAGIC {
        return Err(format!("not a snapshot of this build ({} bytes, expected {})", b.len(), HDR + sz));
    }
    if u32_at(b, 4) != VERSION || u32_at(b, 8) as usize != sz {
        return Err("snapshot version / Game size mismatch (another build)".into());
    }
    let h = fnv(fnv(FNV0, &b[..HDR - 8]), &b[HDR..]);
    if h != u64_at(b, HDR - 8) {
        return Err("snapshot checksum mismatch (corrupted bytes)".into());
    }
    let mut g = std::mem::MaybeUninit::<Game>::uninit();
    // SAFETY: the bytes were produced by `encode` from a valid Game of this exact build (size, version and
    // checksum verified above), so they form a valid Game bit pattern.
    let g = unsafe {
        std::ptr::copy_nonoverlapping(b[HDR..].as_ptr(), g.as_mut_ptr() as *mut u8, sz);
        g.assume_init()
    };
    Ok(Decoded { g, decks: [u32_at(b, 12) as usize, u32_at(b, 16) as usize], fps: [u64_at(b, 20), u64_at(b, 28)] })
}

/// Permute the deck / Prize positions hidden from BOTH seats (see the module doc) and re-seed the game RNG.
pub fn redeal_unknown(g: &mut Game, seed: u64) {
    let mut r = Rng::new(seed);
    let mut buf = [0u16; 66];
    for q in 0..2 {
        let (a, b) = (g.fixed_hidden(q, q), g.fixed_hidden(1 - q, q));
        let (fd, fp) = (a.deck | b.deck, a.prizes | b.prizes);
        let pl = &mut g.p[q];
        let mut k = 0;
        for i in 0..pl.deck.len() {
            if fd & (1 << i) == 0 {
                buf[k] = pl.deck.c[i];
                k += 1;
            }
        }
        for i in 0..pl.prizes.len() {
            if fp & (1 << i) == 0 {
                buf[k] = pl.prizes.c[i];
                k += 1;
            }
        }
        r.shuffle(&mut buf[..k]);
        let mut k = 0;
        for i in 0..pl.deck.len() {
            if fd & (1 << i) == 0 {
                pl.deck.c[i] = buf[k];
                k += 1;
            }
        }
        for i in 0..pl.prizes.len() {
            if fp & (1 << i) == 0 {
                pl.prizes.c[i] = buf[k];
                k += 1;
            }
        }
    }
    g.rng = Rng::new(r.next());
}

/// Number of generic cell features (`VecEnv.cell_features`).
pub const NCELL: usize = 18;

/// Generic, deck-agnostic position features from seat `me`'s view (public information plus its own hand /
/// deck sizes): see `VecEnv.cell_features`.
pub fn cell_features(pool: &ptcg::cards::Pool, g: &Game, me: usize, decks: [usize; 2], out: &mut [i32]) {
    let op = 1 - me;
    let (m, o) = (&g.p[me], &g.p[op]);
    let mut st = [0i32; 3];
    let mut en = [0i32; 2];
    let mut evo_opp = 0;
    for (q, pl) in [(0usize, m), (1, o)] {
        for s in &pl.slots[..pl.n as usize] {
            if s.depth == 0 {
                continue;
            }
            let stage = pool.card(s.top()).stage.min(2) as usize;
            if q == 0 {
                st[stage] += 1;
            } else if stage > 0 {
                evo_opp += 1;
            }
            en[q] += s.n_energy as i32;
        }
    }
    let phase = match g.phase {
        Phase::Main => 0,
        Phase::Choose(_) => 1,
        Phase::Promote(_) => 2,
        Phase::Setup(_) => 3,
        Phase::Over => 4,
    };
    let v = [
        decks[me] as i32,
        decks[op] as i32,
        g.turn as i32,
        m.prizes.len() as i32,
        o.prizes.len() as i32,
        st[0],
        st[1],
        st[2],
        en[0],
        m.hand.len() as i32,
        m.deck.len() as i32,
        m.discard.len() as i32,
        o.n as i32,
        evo_opp,
        en[1],
        o.hand.len() as i32,
        me as i32,
        phase,
    ];
    out[..NCELL].copy_from_slice(&v);
}
