//! Lifts the hard-coded limits that stop the competitors from growing.
//!
//! * [`rules`] holds the decisions as plain functions without access to the game's memory.
//! * `ffi` reads the game state, installs the patches and carries the decisions out.
//!
//! The README describes the original behaviour, every patch and the side effects.

pub(crate) mod ffi;
pub mod rules;
