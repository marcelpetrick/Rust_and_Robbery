// SPDX-License-Identifier: GPL-3.0-or-later
//! Engine-independent game rules for Rust & Robbery.
//!
//! Everything here is plain, deterministic Rust: no engine types, no global
//! state, no hidden randomness. The game crate feeds in positions and events,
//! calls these rules, and applies the results.

pub mod ai;
pub mod animal;
pub mod arc;
pub mod block;
pub mod body;
pub mod bow;
pub mod campaign;
pub mod chest;
pub mod foliage;
pub mod health;
pub mod inventory;
pub mod journal;
pub mod light;
pub mod math;
pub mod menu;
pub mod mission;
pub mod rng;
pub mod save;
pub mod settings;
pub mod stealth;
