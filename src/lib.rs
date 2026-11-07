pub mod bots;
pub mod builder;
pub mod cards;
pub mod deck;
pub mod engine;
pub mod oppmodel;
pub mod par;
pub mod rng;
pub mod state;
pub mod surrogate;

// R5 P1 (F57a): bindings constants
pub use state::{BENCH_SIZE, N_SLOTS};
