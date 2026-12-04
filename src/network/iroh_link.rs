use std::collections::{HashMap, HashSet};
use std::io;
use std::sync::Arc;
use std::sync::atomic::{AtomicU8, Ordering};
use std::time::Duration;

use bytes::Bytes;
use iroh::endpoint::{Connection, presets};
use iroh::{Endpoint, EndpointAddr, EndpointId, SecretKey};
use tokio::sync::mpsc;
use tokio::task::JoinSet;

use super::session::MAX_DATAGRAM;

#[cfg(all(test, feature = "audit12"))]
#[path = "ordered_action_link.rs"]
pub(super) mod ordered_action_link;

const ALPN: &[u8] = b"anti-vs/2";
pub(super) const CONTROL_QUEUE: usize = 128;
pub(super) const SNAPSHOT_QUEUE: usize = 512;
pub(super) const BASELINE_TX_QUEUE: usize = 8;
pub(super) const BASELINE_RX_QUEUE: usize = 2;
const MAX_CONNECTIONS: usize = 12;
const CONNECT_TIMEOUT: Duration = Duration::from_secs(8);
const BASELINE_TIMEOUT: Duration = Duration::from_secs(3);

type Packet = (EndpointId, Bytes);
type ReceivedPacket = (EndpointId, u64, Bytes);

pub(super) struct IrohLink {
    outgoing_control: mpsc::Sender<Packet>,
    incoming_control: mpsc::Receiver<ReceivedPacket>,
    outgoing_snapshots: mpsc::Sender<Packet>,
    incoming_snapshots: mpsc::Receiver<ReceivedPacket>,
    outgoing_baselines: mpsc::Sender<Packet>,
    incoming_baselines: mpsc::Receiver<ReceivedPacket>,
    status: Arc<AtomicU8>,
    metrics: Arc<Metrics>,
}

#[derive(Default)]
struct Metrics {
    #[cfg(all(test, feature = "audit12"))]
    ordered_audit: Arc<ordered_action_link::Audit>,
    #[cfg(test)]
    close_connection: std::sync::atomic::AtomicBool,
    #[cfg(test)]
    datagram_limit: std::sync::atomic::AtomicUsize,
    #[cfg(test)]
    datagrams_over_limit: std::sync::atomic::AtomicUsize,
    connections: std::sync::Mutex<HashMap<EndpointId, u64>>,
    routes: std::sync::Mutex<HashMap<EndpointId, &'static str>>,
    drops: std::sync::atomic::AtomicU64,
}

struct WorkerChannels {
    outbound_control: mpsc::Receiver<Packet>,
    inbound_control: mpsc::Sender<ReceivedPacket>,
    outbound_snapshots: mpsc::Receiver<Packet>,
    inbound_snapshots: mpsc::Sender<ReceivedPacket>,
    outbound_baselines: mpsc::Receiver<Packet>,
    inbound_baselines: mpsc::Sender<ReceivedPacket>,
    status: Arc<AtomicU8>,
    metrics: Arc<Metrics>,
}

impl IrohLink {
    #[cfg(all(test, feature = "audit12"))]
    pub(super) fn ordered_audit(&self) -> Arc<ordered_action_link::Audit> {
        self.metrics.ordered_audit.clone()
    }

    pub(super) fn start(secret: SecretKey, target: Option<EndpointAddr>) -> io::Result<Self> {
        let relay_only = std::env::args().any(|arg| arg == "--iroh-relay-only");
        let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build()?;
        let (link, channels) = Self::channels();
        std::thread::Builder::new().name("anti-vs-iroh".into()).spawn(move || {
            runtime.block_on(run(secret, target, channels, relay_only));
        })?;
        Ok(link)
    }

    fn channels() -> (Self, WorkerChannels) {
        let (outgoing_control, outbound_control) = mpsc::channel(CONTROL_QUEUE);
        let (inbound_control, incoming_control) = mpsc::channel(CONTROL_QUEUE);
        let (outgoing_snapshots, outbound_snapshots) = mpsc::channel(SNAPSHOT_QUEUE);
        let (inbound_snapshots, incoming_snapshots) = mpsc::channel(SNAPSHOT_QUEUE);
        let (outgoing_baselines, outbound_baselines) = mpsc::channel(BASELINE_TX_QUEUE);
        let (inbound_baselines, incoming_baselines) = mpsc::channel(BASELINE_RX_QUEUE);
        let status = Arc::new(AtomicU8::new(0));
        let metrics = Arc::new(Metrics::default());
        let worker_status = Arc::clone(&status);
        (
            Self { outgoing_control, incoming_control, outgoing_snapshots, incoming_snapshots,
                outgoing_baselines, incoming_baselines, metrics: metrics.clone(), status },
            WorkerChannels { outbound_control, inbound_control, outbound_snapshots, inbound_snapshots,
                outbound_baselines, inbound_baselines, metrics, status: worker_status },
        )
    }

    pub(super) fn send(&self, address: EndpointId, bytes: &[u8]) {
        if bytes.len() > MAX_DATAGRAM {
            return;
        }
        let queue = if is_snapshot(bytes) { &self.outgoing_snapshots } else { &self.outgoing_control };
        if let Ok(permit) = queue.try_reserve() {
            permit.send((address, Bytes::copy_from_slice(bytes)));
        } else {
            self.metrics.drops.fetch_add(1, Ordering::Relaxed);
        }
    }

    pub(super) fn connection_id(&self, address: EndpointId) -> Option<u64> {
        self.metrics.connections.lock().unwrap().get(&address).copied()
    }

    fn current_packet(&self, (address, connection, bytes): ReceivedPacket) -> Option<Packet> {
        (self.connection_id(address) == Some(connection)).then_some((address, bytes))
    }

    pub(super) fn recv(&mut self) -> Option<Packet> {
        for _ in 0..CONTROL_QUEUE + SNAPSHOT_QUEUE {
            let packet = self.incoming_control.try_recv().or_else(|_| self.incoming_snapshots.try_recv()).ok()?;
            if let Some(current) = self.current_packet(packet) { return Some(current); }
        }
        None
    }

    pub(super) fn send_baseline(&self, address: EndpointId, header: &[u8], compressed: &[u8]) {
        let Ok(permit) = self.outgoing_baselines.try_reserve() else {
            self.metrics.drops.fetch_add(1, Ordering::Relaxed);
            return;
        };
        let mut data = Vec::with_capacity(header.len() + compressed.len());
        data.extend_from_slice(header);
        data.extend_from_slice(compressed);
        permit.send((address, Bytes::from(data)));
    }

    pub(super) fn recv_baseline(&mut self) -> Option<Packet> {
        for _ in 0..BASELINE_RX_QUEUE {
            let packet = self.incoming_baselines.try_recv().ok()?;
            if let Some(current) = self.current_packet(packet) { return Some(current); }
        }
        None
    }

    pub(super) fn queues(&self) -> ([usize; 6], u64) {
        ([self.incoming_control.len(), self.incoming_snapshots.len(), self.incoming_baselines.len(),
          CONTROL_QUEUE - self.outgoing_control.capacity(), SNAPSHOT_QUEUE - self.outgoing_snapshots.capacity(),
          self.outgoing_baselines.max_capacity() - self.outgoing_baselines.capacity()],
          self.metrics.drops.load(Ordering::Relaxed))
    }

    pub(super) fn route(&self, id: EndpointId) -> &'static str {
        self.metrics.routes.lock().unwrap().get(&id).copied().unwrap_or("iroh")
    }

    pub(super) fn failed(&self) -> bool { self.status.load(Ordering::Relaxed) == 3 }

    pub(super) fn status(&self) -> &'static str {
        match self.status.load(Ordering::Relaxed) {
            1 => "iroh: ожидание соединения",
            2 => "iroh: соединение установлено",
            3 => "Не удалось запустить iroh. Доступно подключение LAN/IP",
            4 => "iroh: прямое соединение",
            5 => "iroh: соединение через relay",
            _ => "iroh: запуск транспорта",
        }
    }

    #[cfg(test)]
    pub(super) fn close_connection(&self) {
        self.metrics.close_connection.store(true, Ordering::Relaxed);
    }

    #[cfg(test)]
    pub(super) fn limit_datagrams(&self, limit: usize) {
        self.metrics.datagram_limit.store(limit, Ordering::Relaxed);
    }

    #[cfg(test)]
    pub(super) fn datagrams_over_limit(&self) -> usize {
        self.metrics.datagrams_over_limit.load(Ordering::Relaxed)
    }

    #[cfg(test)]
    pub(super) fn local_pair(relay_only: bool) -> io::Result<(Self, Self, EndpointId)> {
        Self::test_pair(relay_only, |_, _| {})
    }

    #[cfg(test)]
    pub(super) fn test_pair(
        relay_only: bool,
        configure: impl FnOnce(&Self, &Self),
    ) -> io::Result<(Self, Self, EndpointId)> {
        let (host, host_channels) = Self::channels();
        let (client, client_channels) = Self::channels();
        configure(&host, &client);
        let host_secret = new_secret()?;
        let host_id = host_secret.public();
        let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build()?;
        std::thread::spawn(move || runtime.block_on(async move {
            let host_builder = Endpoint::builder(presets::Minimal)
                .secret_key(host_secret)
                .alpns(vec![ALPN.to_vec()]);
            let client_builder = Endpoint::builder(presets::Minimal);
            let select_route = |builder: iroh::endpoint::Builder| {
                if relay_only {
                    force_relay(builder)
                } else {
                    builder.relay_mode(iroh::RelayMode::Disabled)
                }
            };
            let host_endpoint = select_route(host_builder).bind().await.unwrap();
            let client_endpoint = select_route(client_builder).bind().await.unwrap();
            if relay_only {
                tokio::time::timeout(CONNECT_TIMEOUT, host_endpoint.online()).await.unwrap();
            }
            let address = host_endpoint.addr();
            tokio::join!(
                run_endpoint(host_endpoint, None, host_channels),
                run_endpoint(client_endpoint, Some(address), client_channels),
            );
        }));
        Ok((host, client, host_id))
    }
}

fn is_snapshot(bytes: &[u8]) -> bool {
    bytes.starts_with(&super::session::SNAPSHOT_MAGIC)
}

async fn next_datagram(
    control: &mut mpsc::Receiver<Packet>,
    snapshots: &mut mpsc::Receiver<Packet>,
) -> Option<Packet> {
    tokio::select! {
        biased;
        packet = control.recv() => packet,
        packet = snapshots.recv() => packet,
    }
}

#[cfg(test)]
pub(super) struct TestQueues {
    id: EndpointId,
    channels: WorkerChannels,
}

#[cfg(test)]
impl TestQueues {
    pub(super) fn new(id: EndpointId, remote: EndpointId) -> (IrohLink, Self) {
        let (link, channels) = IrohLink::channels();
        channels.metrics.connections.lock().unwrap().insert(remote, 1);
        (link, Self { id, channels })
    }

    /// Transfer queued messages with the same bounds as the QUIC reader.
    pub(super) fn forward_to(&mut self, peer: &Self) {
        let from = &mut self.channels;
        let to = &peer.channels;
        for (rx, tx) in [
            (&mut from.outbound_control, &to.inbound_control),
            (&mut from.outbound_snapshots, &to.inbound_snapshots),
            (&mut from.outbound_baselines, &to.inbound_baselines),
        ] {
            while let Ok((address, bytes)) = rx.try_recv() {
                assert_eq!(address, peer.id);
                if tx.try_send((self.id, 1, bytes)).is_err() {
                    to.metrics.drops.fetch_add(1, Ordering::Relaxed);
                }
            }
        }
    }
}

pub(super) fn new_secret() -> io::Result<SecretKey> {
    let mut bytes = [0; 32];
    getrandom::fill(&mut bytes).map_err(|error| io::Error::other(error.to_string()))?;
    Ok(SecretKey::from_bytes(&bytes))
}

pub(super) fn invitation(endpoint: EndpointId, capability: [u8; 16]) -> String {
    let token: String = capability.iter().map(|byte| format!("{byte:02x}")).collect();
    format!("iroh://{endpoint}/{token}")
}

pub(super) fn parse_invitation(text: &str) -> io::Result<(EndpointAddr, [u8; 16])> {
    let invalid = || io::Error::new(io::ErrorKind::InvalidInput, "Некорректное приглашение iroh");
    let (endpoint, capability) = text.trim().strip_prefix("iroh://")
        .and_then(|value| value.split_once('/')).ok_or_else(invalid)?;
    if capability.len() != 32 || !capability.is_ascii() {
        return Err(invalid());
    }
    let endpoint = endpoint.parse::<EndpointId>().map_err(|_| invalid())?;
    let mut token = [0; 16];
    for (i, element) in token.iter_mut().enumerate() {
        *element = u8::from_str_radix(&capability[2 * i..2 * i + 2], 16).map_err(|_| invalid())?;
    }
    Ok((EndpointAddr::new(endpoint), token))
}

fn force_relay(builder: iroh::endpoint::Builder) -> iroh::endpoint::Builder {
    builder.clear_ip_transports().relay_mode(iroh::RelayMode::Default)
}

async fn run(
    secret: SecretKey,
    target: Option<EndpointAddr>,
    channels: WorkerChannels,
    relay_only: bool,
) {
    let builder = Endpoint::builder(presets::N0)
        .secret_key(secret)
        .alpns(if target.is_none() { vec![ALPN.to_vec()] } else { Vec::new() });
    let builder = if relay_only {
        eprintln!("[net] iroh policy=relay-only");
        force_relay(builder)
    } else {
        builder
    };
    let endpoint = match builder.bind()
        .await
    {
        Ok(endpoint) => endpoint,
        Err(error) => {
            eprintln!("Unable to bind iroh endpoint: {error}");
            channels.status.store(3, Ordering::Relaxed);
            return;
        }
    };
    run_endpoint(endpoint, target, channels).await;
}

async fn run_endpoint(
    endpoint: Endpoint,
    target: Option<EndpointAddr>,
    channels: WorkerChannels,
) {
    let WorkerChannels { mut outbound_control, inbound_control, mut outbound_snapshots, inbound_snapshots,
        mut outbound_baselines, inbound_baselines, metrics, status } = channels;
    let is_client = target.is_some();
    status.store(1, Ordering::Relaxed);
    let mut retry = tokio::time::interval(Duration::from_millis(500));
    retry.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
    let mut handshakes = JoinSet::new();
    let mut readers = JoinSet::new();
    let mut baseline_transfers = JoinSet::new();
    let mut active_baselines = HashSet::new();
    let mut connection_serial = 0_u64;
    let mut connections = HashMap::<EndpointId, Connection>::new();
    #[cfg(all(test, feature = "audit12"))]
    let mut action_channels = HashMap::new();
    loop {
        tokio::select! {
            packet = next_datagram(&mut outbound_control, &mut outbound_snapshots) => {
                let Some((address, bytes)) = packet else { break; };
                if let Some(connection) = connections.get(&address) {
                    #[cfg(all(test, feature = "audit12"))]
                    if metrics.ordered_audit.intercept(address, &bytes, &action_channels) {
                        continue;
                    }
                    #[cfg(test)]
                    {
                        let limit = metrics.datagram_limit.load(Ordering::Relaxed);
                        if limit > 0 && bytes.len() > limit {
                            metrics.datagrams_over_limit.fetch_add(1, Ordering::Relaxed);
                            continue;
                        }
                    }
                    if connection.max_datagram_size().is_some_and(|limit| bytes.len() <= limit) {
                        let _ = connection.send_datagram(bytes);
                    }
                }
            }
            baseline = outbound_baselines.recv(), if !is_client => {
                let Some((address, data)) = baseline else { break; };
                if let Some(connection) = connections.get(&address) {
                    if active_baselines.insert(address) {
                        let connection = connection.clone();
                        baseline_transfers.spawn(async move {
                            let _ = tokio::time::timeout(BASELINE_TIMEOUT, async {
                                let mut stream = connection.open_uni().await.ok()?;
                                stream.write_all(&data).await.ok()?;
                                stream.finish().ok()?;
                                stream.stopped().await.ok()
                            }).await;
                            address
                        });
                    }
                }
            }
            result = baseline_transfers.join_next(), if !baseline_transfers.is_empty() => {
                if let Some(Ok(address)) = result {
                    active_baselines.remove(&address);
                }
            }
            incoming = endpoint.accept(),
                if target.is_none() && connections.len() + handshakes.len() < MAX_CONNECTIONS =>
            {
                let Some(incoming) = incoming else { break; };
                handshakes.spawn(async move {
                    tokio::time::timeout(CONNECT_TIMEOUT, async move { incoming.await })
                        .await.ok()?.ok()
                });
            }
            result = handshakes.join_next(), if !handshakes.is_empty() => {
                if let Some(Ok(Some(connection))) = result {
                    let address = connection.remote_id();
                    let id = connection.stable_id();
                    connection_serial += 1;
                    let serial = connection_serial;
                    metrics.connections.lock().unwrap().insert(address, serial);
                    if let Some(old) = connections.insert(address, connection.clone()) {
                        old.close(0_u32.into(), b"reconnected");
                    }
                    status.store(2, Ordering::Relaxed);
                    let inbound_control = inbound_control.clone();
                    let inbound_snapshots = inbound_snapshots.clone();
                    let inbound_baselines = inbound_baselines.clone();
                    metrics.routes.lock().unwrap().remove(&address);
                    let metrics = metrics.clone();
                    #[cfg(all(test, feature = "audit12"))]
                    let ordered = metrics.ordered_audit.enabled().then(|| {
                        let (tx, rx) = mpsc::channel(CONTROL_QUEUE);
                        action_channels.insert(address, tx);
                        rx
                    });
                    readers.spawn(async move {
                        let datagrams = async {
                            while let Ok(packet) = connection.read_datagram().await {
                                if packet.len() <= MAX_DATAGRAM {
                                    let queue = if is_snapshot(&packet) { &inbound_snapshots } else { &inbound_control };
                                    if let Err(error) = queue.try_send((address, serial, packet)) {
                                        if matches!(error, mpsc::error::TrySendError::Closed(_)) { break; }
                                        metrics.drops.fetch_add(1, Ordering::Relaxed);
                                    }
                                }
                            }
                        };
                        let regular = async {
                            if is_client {
                                let baselines = async {
                                    while let Ok(mut stream) = connection.accept_uni().await {
                                        if let Ok(Ok(data)) = tokio::time::timeout(
                                            BASELINE_TIMEOUT, stream.read_to_end(super::session::MAX_BASELINE_PACKET)
                                        ).await {
                                            if inbound_baselines.try_send((address, serial, Bytes::from(data))).is_err() {
                                                metrics.drops.fetch_add(1, Ordering::Relaxed);
                                            }
                                        }
                                    }
                                };
                                tokio::select! {
                                    _ = datagrams => {},
                                    _ = baselines => {},
                                }
                            } else {
                                datagrams.await;
                            }
                        };
                        #[cfg(all(test, feature = "audit12"))]
                        if let Some(outgoing) = ordered {
                            tokio::select! {
                                _ = regular => {},
                                _ = ordered_action_link::exchange(&connection, is_client, outgoing, &inbound_control, serial) => {},
                            }
                        } else {
                            regular.await;
                        }
                        #[cfg(not(all(test, feature = "audit12")))]
                        regular.await;
                        (address, id)
                    });
                }
            }
            result = readers.join_next(), if !readers.is_empty() => {
                if let Some(Ok((address, id))) = result {
                    if connections.get(&address).is_some_and(|connection| connection.stable_id() == id) {
                        connections.remove(&address);
                        #[cfg(all(test, feature = "audit12"))]
                        action_channels.remove(&address);
                        metrics.connections.lock().unwrap().remove(&address);
                        metrics.routes.lock().unwrap().remove(&address);
                        if connections.is_empty() {
                            status.store(1, Ordering::Relaxed);
                        }
                    }
                }
            }
            _ = retry.tick() => {
                #[cfg(test)]
                if metrics.close_connection.swap(false, Ordering::Relaxed) {
                    for connection in connections.values() { connection.close(0_u32.into(), b"test disconnect"); }
                }
                for (&address, connection) in &connections {
                    let paths = connection.paths();
                    let route = match paths.iter().find(|path| path.is_selected()) {
                        Some(path) if path.is_relay() => 5,
                        Some(path) if path.is_ip() => 4,
                        _ => 2,
                    };
                    metrics.routes.lock().unwrap().insert(address, match route {
                        4 => "direct", 5 => "relay", _ => "iroh",
                    });
                    if is_client { status.store(route, Ordering::Relaxed); }
                }
                if let Some(addr) = target.clone().filter(|_| connections.is_empty()) {
                    if handshakes.is_empty() {
                        let endpoint = endpoint.clone();
                        handshakes.spawn(async move {
                            tokio::time::timeout(CONNECT_TIMEOUT, endpoint.connect(addr, ALPN))
                                .await.ok()?.ok()
                        });
                    }
                }
            }
        }
    }
    endpoint.close().await;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn invitation_roundtrip_and_field_validation() {
        let id = new_secret().unwrap().public();
        let token = [0xab; 16];
        let invite = invitation(id, token);
        let (address, decoded) = parse_invitation(&invite).unwrap();
        assert_eq!(address.id, id);
        assert_eq!(decoded, token);
        assert!(parse_invitation(&format!("iroh://{id}/abc")).is_err());
        assert!(parse_invitation("127.0.0.1:34000").is_err());
    }

    #[test]
    fn queued_packets_from_retired_quic_connection_are_discarded() {
        let (mut link, worker) = IrohLink::channels();
        let id = new_secret().unwrap().public();
        worker.metrics.connections.lock().unwrap().insert(id, 2);
        for queue in [&worker.inbound_control, &worker.inbound_baselines] {
            for serial in [1, 2] {
                queue.try_send((id, serial, Bytes::from(vec![serial as u8]))).unwrap();
            }
        }
        assert_eq!(link.recv(), Some((id, Bytes::from_static(&[2]))));
        assert_eq!(link.recv_baseline(), Some((id, Bytes::from_static(&[2]))));
    }

    #[test]
    fn datagram_budgets_prioritize_control_over_snapshots() {
        let (mut link, mut worker) = IrohLink::channels();
        let id = new_secret().unwrap().public();
        worker.metrics.connections.lock().unwrap().insert(id, 1);
        let snapshot = Bytes::from_static(&super::super::session::SNAPSHOT_MAGIC);
        let control = Bytes::from_static(b"control");
        for _ in 0..SNAPSHOT_QUEUE {
            link.send(id, &snapshot);
            worker.inbound_snapshots.try_send((id, 1, snapshot.clone())).unwrap();
        }
        link.send(id, &snapshot);
        assert_eq!(link.queues(), ([0, SNAPSHOT_QUEUE, 0, 0, SNAPSHOT_QUEUE, 0], 1));
        assert_eq!(worker.outbound_snapshots.len(), SNAPSHOT_QUEUE);
        assert_eq!(link.incoming_snapshots.len(), SNAPSHOT_QUEUE);
        link.send(id, &control);
        worker.inbound_control.try_send((id, 1, control.clone())).unwrap();
        assert_eq!(link.recv(), Some((id, control.clone())));

        let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
        let first = runtime.block_on(next_datagram(&mut worker.outbound_control, &mut worker.outbound_snapshots));
        assert_eq!(first, Some((id, control)));
    }
}
