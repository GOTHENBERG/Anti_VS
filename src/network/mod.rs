mod client_effects;
pub(crate) mod client_projection;
pub mod driver;
#[cfg(feature = "iroh-net")]
mod iroh_link;
pub mod snapshot;
mod snapshot_projection;
mod snapshot_validation;
pub(crate) mod snapshot_v1;
pub(crate) mod snapshot_codec;
pub mod session;

const SNAPSHOT_INTERVAL: std::time::Duration = std::time::Duration::from_millis(100);
