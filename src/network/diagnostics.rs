use super::*;
use std::fmt::Write;

#[derive(Clone, Copy, Default, Serialize, Deserialize)]
pub(super) struct Probe {
    pub serial: u64,
    pub attempts: u64,
    rtt_ms: Option<u64>,
    jitter_ms: Option<u64>,
}

impl Probe {
    pub fn sample(&mut self, elapsed: Duration) {
        let ms = elapsed.as_millis() as u64;
        self.jitter_ms = self.rtt_ms.map(|previous| previous.abs_diff(ms));
        self.rtt_ms = Some(ms);
    }
}

#[derive(Default)]
pub(super) struct Flow {
    pub probe: Probe,
    pub tx: u64,
    pub rx: u64,
}

impl Flow {
    fn report(&self, log: &mut String, id: Option<PlayerId>, route: &str) {
        let _ = write!(
            log,
            " guest={id:?} route={route} attempts={} probes={} rtt_ms={:?} jitter_ms={:?} tx_offered_bytes={} rx_bytes={}",
            self.probe.attempts,
            self.probe.serial,
            self.probe.rtt_ms,
            self.probe.jitter_ms,
            self.tx,
            self.rx
        );
    }
}

#[derive(Default)]
pub(super) struct Monitor {
    pub tick: Option<u32>,
    warning: Option<(Instant, &'static str)>,
    pressure: Option<Instant>,
    saturated_polls: u64,
    drops: u64,
    last_sample: Option<Instant>,
    last_log: Option<Instant>,
    label: String,
}

impl Monitor {
    pub fn warn(&mut self, now: Instant, warning: &'static str) {
        self.warning = Some((now, warning));
    }

    pub fn saturated(&mut self, now: Instant) {
        self.saturated_polls += 1;
        self.pressure = Some(now);
    }

    pub fn reset_match(&mut self) {
        self.tick = None;
        self.warning = None;
        self.request_sample();
    }

    pub fn request_sample(&mut self) {
        self.last_sample = None;
    }

    fn finish(&self, now: Instant, label: &mut String, log: &mut String) {
        let recent = |t| now.saturating_duration_since(t) < Duration::from_secs(4);
        if let Some((_, text)) = self.warning.filter(|(t, _)| recent(*t)) {
            let _ = write!(label, " · {text}");
        }
        if self.pressure.is_some_and(recent) {
            label.push_str(" · Перегрузка сети");
        }
        let _ = write!(
            log,
            " tick={:?} saturated_polls={} queue_drops={}",
            self.tick, self.saturated_polls, self.drops
        );
    }
}

impl Link {
    fn route(&self, address: Address) -> &'static str {
        match (self, address) {
            (Self::Udp(_), Address::Udp(_)) => "LAN",
            #[cfg(feature = "iroh-net")]
            (Self::Iroh(link), Address::Iroh(id)) => link.route(id),
            #[cfg(feature = "iroh-net")]
            _ => "?",
        }
    }

    fn queues(&self) -> ([usize; 6], u64) {
        match self {
            Self::Udp(_) => ([0; 6], 0),
            #[cfg(feature = "iroh-net")]
            Self::Iroh(link) => link.queues(),
        }
    }
}

impl ClientState {
    fn stage(&self, now: Instant) -> &str {
        if let Some(reason) = &self.notice {
            return reason;
        }
        if self.connected(now) {
            return "В игре";
        }
        if self
            .last_welcome
            .into_iter()
            .chain(self.last_snapshot_received)
            .max()
            .is_some_and(|t| now.saturating_duration_since(t) >= CLIENT_TIMEOUT)
        {
            return "Связь с хостом потеряна · восстановление";
        }
        if self.last_snapshot_received.is_some() {
            return "Нет свежего снимка · восстановление";
        }
        if self.player_id.is_some() {
            return "Ожидание первого снимка";
        }
        #[cfg(feature = "iroh-net")]
        if let Link::Iroh(link) = &self.link {
            if link.failed()
                || (self.flow.probe.attempts < 24 && self.link.route(self.host) == "iroh")
            {
                return link.status();
            }
        }
        if self.flow.probe.attempts >= 24 {
            return "Хост не отвечает · повтор входа";
        }
        "Ожидание допуска"
    }
}

impl UdpDriver {
    pub fn network_label(&self) -> &str {
        match &self.mode {
            SessionMode::Client(c) => &c.monitor.label,
            SessionMode::Host(h) => &h.monitor.label,
            SessionMode::Local(_) => "",
        }
    }

    // Allowlist only. Never format packets, names, endpoint addresses or credentials.
    fn diagnostics(&self, now: Instant) -> (String, String) {
        let mut log = String::new();
        let mut label;
        match &self.mode {
            SessionMode::Client(c) => {
                let route = c.link.route(c.host);
                label = format!("{route} · {}", c.stage(now));
                if let Some(id) = c.player_id {
                    let _ = write!(label, " · Босс #{id}");
                }
                c.flow.report(&mut log, c.player_id, route);
                let age = c
                    .last_snapshot_received
                    .map(|t| now.saturating_duration_since(t).as_millis());
                let _ = write!(
                    log,
                    " snapshot_age_ms={age:?} interpolation_ms={} actions={} assemblies={}",
                    c.interpolation_ms,
                    c.actions.len(),
                    c.pending_snapshots.len()
                );
                c.monitor.finish(now, &mut label, &mut log);
            }
            SessionMode::Host(h) => {
                let capacity = MAX_BOSSES - usize::from(h.primary_reserved);
                label = format!("Хост · занято {}/{capacity}", h.peers.len());
                if h.peers.is_empty() {
                    label.push_str(" · ");
                    label.push_str(match &h.link {
                        Link::Udp(_) => "LAN",
                        #[cfg(feature = "iroh-net")]
                        Link::Iroh(link) => link.status(),
                    });
                }
                for p in &h.peers {
                    let route = h.link.route(p.address);
                    let state = if p.disconnected {
                        " резерв"
                    } else if p.ready {
                        ""
                    } else {
                        " вход"
                    };
                    let _ = write!(label, " · #{} {route}{state}", p.id);
                    p.flow.report(&mut log, Some(p.id), route);
                    let _ = write!(
                        log,
                        " ready={} disconnected={} pending_action={} in_flight={}",
                        p.ready,
                        p.disconnected,
                        p.action_to_deliver.is_some(),
                        p.in_flight.is_some()
                    );
                }
                h.monitor.finish(now, &mut label, &mut log);
            }
            SessionMode::Local(_) => return (String::new(), log),
        }
        (label, log)
    }

    pub(super) fn record_diagnostics(&mut self, now: Instant) {
        let (monitor, link) = match &mut self.mode {
            SessionMode::Client(c) => (&mut c.monitor, &c.link),
            SessionMode::Host(h) => (&mut h.monitor, &h.link),
            SessionMode::Local(_) => return,
        };
        if monitor
            .last_sample
            .is_some_and(|t| now.duration_since(t) < Duration::from_millis(250))
        {
            return;
        }
        monitor.last_sample = Some(now);
        let (queues, drops) = link.queues();
        if drops != monitor.drops {
            monitor.drops = drops;
            monitor.pressure = Some(now);
        }
        let (label, log) = self.diagnostics(now);
        let monitor = match &mut self.mode {
            SessionMode::Client(c) => &mut c.monitor,
            SessionMode::Host(h) => &mut h.monitor,
            SessionMode::Local(_) => return,
        };
        if label != monitor.label
            || monitor
                .last_log
                .is_none_or(|t| now.duration_since(t) >= Duration::from_secs(2))
        {
            eprintln!("[net] {label}{log} queues_rx_tx_control_snapshot_base={queues:?}");
            monitor.last_log = Some(now);
            monitor.label = label;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn diagnostic_output_excludes_capabilities_and_names() {
        let (mut host, mut guest, _, _) = super::super::tests::pair(|_| {});
        let now = Instant::now();
        let SessionMode::Host(h) = &mut host.mode else {
            unreachable!()
        };
        let SessionMode::Client(c) = &mut guest.mode else {
            unreachable!()
        };
        assert_eq!(h.peers[0].flow.tx, c.flow.rx);
        assert_eq!(h.peers[0].flow.rx, c.flow.tx);
        assert!(c.flow.probe.rtt_ms.is_some());
        assert_eq!(c.flow.probe.attempts, 1);
        let secret = "iroh://private/".to_owned() + &"ab".repeat(16);
        h.invite_code = Some(secret.clone());
        h.invitation = Some([0xab; 16]);
        h.peers[0].resume = [0xcd; 16];
        h.peers[0].name = secret.clone();
        c.name = secret.clone();
        c.invitation = h.invitation;
        c.credentials.as_mut().unwrap().resume = [0xcd; 16];
        for driver in [&host, &guest] {
            let (hud, log) = driver.diagnostics(now);
            assert!(log.contains("route=LAN"));
            let output = format!("{hud}{log}").replace(' ', "");
            for forbidden in ["iroh://", "abababab", "cdcdcdcd", "171,171", "205,205"] {
                assert!(!output.contains(forbidden));
            }
        }
        assert_eq!(host.invitation_code(), Some(secret.as_str()));
        assert!(guest.invitation_code().is_none());
    }

    #[test]
    fn join_errors_timing_and_warning_lifetime() {
        let mut guest =
            UdpDriver::client("127.0.0.1:9".parse().unwrap(), "test".into(), 0).unwrap();
        let SessionMode::Client(c) = &mut guest.mode else {
            unreachable!()
        };
        let now = Instant::now();
        let nonce = c.nonce;
        assert_eq!(c.stage(now), "Ожидание допуска");
        c.receive_control(
            ControlPacket::RejectVersion {
                supported: 7,
                nonce,
            },
            now,
        );
        assert!(c.stage(now).contains("версия"));
        for (room_full, reason) in [(true, "мест"), (false, "Приглашение")] {
            c.receive_control(ControlPacket::RejectJoin { nonce, room_full }, now);
            assert!(c.stage(now).contains(reason));
        }
        let credentials = Credentials {
            generation: 1,
            room: [1; 16],
            epoch: 1,
            resume: [2; 16],
        };
        let welcome = |echo| ControlPacket::Welcome {
            echo,
            nonce,
            credentials,
            player_id: 1,
            version: PROTOCOL_VERSION,
        };
        for (serial, ms) in [(1, 45), (2, 62)] {
            c.flow.probe.serial = serial;
            c.last_hello = now - Duration::from_millis(ms);
            c.awaiting_echo = true;
            c.receive_control(welcome(serial - 1), now);
            assert!(c.awaiting_echo);
            c.receive_control(welcome(serial), now);
            c.receive_control(welcome(serial), now);
        }
        assert_eq!(c.flow.probe.rtt_ms, Some(62));
        assert_eq!(c.flow.probe.jitter_ms, Some(17));
        assert_eq!(c.stage(now), "Ожидание первого снимка");
        c.last_snapshot_received = Some(now);
        assert_eq!(c.stage(now), "В игре");
        assert!(c.stage(now + SNAPSHOT_STALE).contains("восстановление"));
        assert!(c.stage(now + CLIENT_TIMEOUT).contains("потеряна"));
        c.enqueue_action(PlayerAction::Dash { move_dir: ZERO, aim_dir: ZERO });
        c.receive_control(
            ControlPacket::Result {
                generation: credentials.generation,
                room: credentials.room,
                epoch: 1,
                id: 1,
                accepted: false,
            },
            now,
        );
        c.receive_control(welcome(0), now);
        c.monitor.saturated(now);
        let (label, _) = guest.diagnostics(now);
        assert!(label.contains("отклонил") && label.contains("Перегрузка"));
        assert!(
            !guest
                .diagnostics(now + Duration::from_secs(4))
                .0
                .contains("отклонил")
        );
    }
}
