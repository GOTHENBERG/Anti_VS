//! Authoritative match rules and tools that run without a window or transport.
#![allow(dead_code)]

pub mod ai;
#[cfg(feature = "allocation-profile")]
pub mod allocation_profile;
#[cfg(feature = "allocation-profile")]
#[path = "bench/audit_timing.rs"]
pub mod audit_timing;
pub mod authority;
pub mod cli;
pub mod content;
pub mod core;
pub mod ecs;
pub mod presentation;
pub mod protocol;
pub mod replay_fixture;
