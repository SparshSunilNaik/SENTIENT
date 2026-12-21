#![recursion_limit = "256"]
#![allow(clippy::too_many_arguments)]
//! SENTIENT simulation core: a deterministic, offline artificial society.
//!
//! The crate has no I/O. Everything here is pure, seeded and serializable so the
//! same seed and ordered inputs always reproduce the same history.

pub mod agents;
pub mod ambitions;
pub mod chronicle;
pub mod community;
pub mod control;
pub mod daily;
pub mod development;
pub mod economy;
pub mod info;
pub mod interview;
pub mod invariants;
pub mod lifecycle;
pub mod lifestory;
pub mod map;
pub mod memory;
pub mod model;
pub mod rng;
pub mod scenarios;
pub mod social;
pub mod time;
pub mod views;
pub mod world;
pub mod worldgen;

pub use world::{World, WorldConfig};

/// Create a new world from a seed and configuration.
pub fn new_world(seed: u64, config: WorldConfig) -> World {
    worldgen::generate(seed, config)
}
