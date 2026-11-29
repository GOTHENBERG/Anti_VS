use crate::protocol::commands::Command;
use crate::ecs::world::{ReplicationFrame, World};
use crate::network::snapshot::WorldSnapshot;

pub trait NetworkDriver {
    fn send_command(&mut self, cmd: Command);
    /// Replaces the current batch and lets the driver reuse the previous batch's allocation.
    fn poll_commands_into(&mut self, batch: &mut Vec<Command>);
    #[cfg(test)]
    fn poll_commands(&mut self) -> Vec<Command> {
        let mut batch = Vec::new();
        self.poll_commands_into(&mut batch);
        batch
    }
    fn is_network_client(&self) -> bool { false }
    fn is_network_host(&self) -> bool { false }
    fn is_networked(&self) -> bool { false }
    fn is_network_connected(&self) -> bool { false }
    fn assigned_player_id(&self) -> Option<u8> { None }
    fn take_snapshot(&mut self) -> Option<WorldSnapshot> { None }
    fn confirm_snapshot(&mut self, _sequence: u32) {}
    fn publish_snapshot(&mut self, _frame: &ReplicationFrame<'_>) {}
    fn rejoin_commands(&self) -> Vec<Command> { Vec::new() }
    fn begin_match(&mut self) {}
    fn finish_remote_action(&mut self, _player_id: u8, _action_id: u64, _accepted: bool) {}
    fn connection_notice(&self) -> Option<&str> { None }
    fn advance_presentation(&mut self, _world: &mut World) {}
    fn authoritative_match_outcome(&self) -> Option<crate::protocol::commands::MatchOutcome> { None }
}
