mod client_effects;
pub(crate) mod client_projection;
pub mod driver;
#[cfg(feature = "iroh-net")]
mod iroh_link;
pub use crate::protocol::snapshot;
pub use crate::protocol::snapshot_v1;
pub(crate) mod snapshot_codec;
pub mod session;

use crate::protocol::SNAPSHOT_INTERVAL;

#[cfg(test)]
mod snapshot_guest_tests;
#[cfg(test)]
mod snapshot_v1_tests;

pub(crate) fn wan_metrics_enabled() -> bool {
    static ENABLED: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ENABLED.get_or_init(|| std::env::var_os("ANTI_VS_WAN_METRICS").is_some_and(|value| value == "1"))
}

pub(crate) fn wan_probe_enabled() -> bool {
    static ENABLED: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ENABLED.get_or_init(|| std::env::var_os("ANTI_VS_WAN_PROBE").is_some_and(|value| value == "1"))
}

pub(crate) fn metric_action_kind(action: crate::protocol::commands::PlayerAction) -> &'static str {
    use crate::protocol::commands::PlayerAction;
    match action {
        PlayerAction::Dash { .. } => "dash",
        PlayerAction::Pause { paused: true } => "pause",
        PlayerAction::Pause { paused: false } => "resume",
        PlayerAction::SelectPerk { .. } => "perk",
    }
}

#[cfg(test)]
mod n1_wire_contract;
