//! Test-only Action/Result channel. Baselines and ordinary datagrams use the release paths.
use super::*;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicUsize};

pub(in super::super) const ACTION: &[u8] = b"{\"Action\":";
pub(in super::super) const RESULT: &[u8] = b"{\"Result\":";
pub(in super::super) const INPUT: &[u8] = b"{\"Input\":";
pub(in super::super) const CONFIRM_SNAPSHOT: &[u8] = b"{\"ConfirmSnapshot\":";

struct Fault {
    prefix: &'static [u8],
    remaining: usize,
    delay: Duration,
}

pub(in super::super) struct Frame {
    bytes: Bytes,
    delay: Duration,
}

#[derive(Default)]
pub(in super::super) struct Audit {
    enabled: AtomicBool,
    fault: Mutex<Option<Fault>>,
    pub(in super::super) hits: AtomicUsize,
    pub(in super::super) queue_drops: AtomicUsize,
}

impl Audit {
    pub(in super::super) fn enable(&self) {
        self.enabled.store(true, Ordering::Relaxed);
    }

    pub(super) fn enabled(&self) -> bool {
        self.enabled.load(Ordering::Relaxed)
    }

    pub(in super::super) fn fault(&self, prefix: &'static [u8], remaining: usize, delay_ms: u64) {
        *self.fault.lock().unwrap() = Some(Fault {
            prefix,
            remaining,
            delay: Duration::from_millis(delay_ms),
        });
        self.hits.store(0, Ordering::Relaxed);
    }

    pub(super) fn intercept(
        &self,
        address: EndpointId,
        bytes: &Bytes,
        channels: &HashMap<EndpointId, mpsc::Sender<Frame>>,
    ) -> bool {
        let ordered = self.enabled() && (bytes.starts_with(ACTION) || bytes.starts_with(RESULT));
        let mut delay = Duration::ZERO;
        if let Some(fault) = self.fault.lock().unwrap().as_mut() {
            if fault.remaining > 0 && bytes.starts_with(fault.prefix) {
                fault.remaining -= 1;
                self.hits.fetch_add(1, Ordering::Relaxed);
                if !ordered {
                    return true;
                }
                delay = fault.delay;
            }
        }
        if ordered
            && channels.get(&address).is_none_or(|tx| {
                tx.try_send(Frame {
                    bytes: bytes.clone(),
                    delay,
                })
                .is_err()
            })
        {
            self.queue_drops.fetch_add(1, Ordering::Relaxed);
        }
        ordered
    }
}

pub(super) async fn exchange(
    connection: &Connection,
    is_client: bool,
    mut outgoing: mpsc::Receiver<Frame>,
    incoming: &mpsc::Sender<ReceivedPacket>,
    serial: u64,
) -> Option<()> {
    let (mut send, mut recv) = if is_client {
        connection.open_bi().await.ok()?
    } else {
        connection.accept_bi().await.ok()?
    };
    let remote = connection.remote_id();
    let writer = async {
        while let Some(frame) = outgoing.recv().await {
            if !frame.delay.is_zero() {
                tokio::time::sleep(frame.delay).await;
            }
            let len = u16::try_from(frame.bytes.len()).ok()?;
            send.write_all(&len.to_be_bytes()).await.ok()?;
            send.write_all(&frame.bytes).await.ok()?;
        }
        Some(())
    };
    let reader = async {
        loop {
            let mut len = [0; 2];
            recv.read_exact(&mut len).await.ok()?;
            let len = usize::from(u16::from_be_bytes(len));
            if !(1..=MAX_DATAGRAM).contains(&len) {
                return None;
            }
            let mut bytes = vec![0; len];
            recv.read_exact(&mut bytes).await.ok()?;
            let prefix = if is_client { RESULT } else { ACTION };
            if !bytes.starts_with(prefix) {
                return None;
            }
            incoming
                .send((remote, serial, Bytes::from(bytes)))
                .await
                .ok()?;
        }
    };
    tokio::select! {
        result = writer => result,
        result = reader => result,
    }
}
