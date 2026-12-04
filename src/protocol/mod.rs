pub mod commands;
pub mod events;
#[path = "../network/snapshot.rs"]
pub mod snapshot;
#[path = "../network/snapshot_v1.rs"]
pub mod snapshot_v1;
#[path = "../network/snapshot_projection.rs"]
mod snapshot_projection;
#[path = "../network/snapshot_validation.rs"]
mod snapshot_validation;

pub const SNAPSHOT_INTERVAL: std::time::Duration = std::time::Duration::from_millis(100);
