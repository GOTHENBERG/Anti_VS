//! Paired codec measurements on the same frames of the live combat simulation.
use super::*;
use crate::{
    ecs::systems::tick::BossInput,
    network::session::replication_audit::{GuestBase, difference},
    protocol::commands::NetVec2,
};

fn quantize(s: &mut WorldSnapshot) -> (f32, usize) {
    let mut maximum = 0.0f32;
    let mut count = 0;
    let mut round = |p: &mut NetVec2| {
        let original = vec2(p.x, p.y);
        let quantized = (original * 4.).round() * 0.25;
        maximum = maximum.max(original.distance(quantized));
        *p = quantized.into();
        count += 1;
    };
    for b in &mut s.bosses {
        round(&mut b.pos);
        if let Some((a, b, _)) = &mut b.death_ray {
            round(a);
            round(b);
        }
    }
    for m in &mut s.mobs {
        round(&mut m.pos);
    }
    for p in &mut s.projectiles {
        round(&mut p.pos);
    }
    for g in &mut s.gems {
        round(&mut g.pos);
    }
    for p in &mut s.acid_pools {
        round(&mut p.pos);
    }
    for p in &mut s.structures {
        round(&mut p.pos);
    }
    for p in &mut s.black_holes {
        round(&mut p.center_pos);
    }
    for (a, b, _) in &mut s.lightning_arcs {
        round(a);
        round(b);
    }
    (maximum, count)
}

fn wire(len: usize) -> usize {
    len + SNAPSHOT_HEADER_LEN * len.div_ceil(SNAPSHOT_CHUNK_PAYLOAD)
}

#[test]
#[ignore = "paired codecs and authoritative motion for audit 12"]
fn sol12_captures() {
    for spread in [false, true] {
        let mut w = populate_bench_world(
            DEFAULT_SPATIAL_BACKEND,
            20_000,
            8,
            MobLayout::DenseHorde,
            true,
            320,
            350,
        );
        w.structures.clear();
        // Live guests select one of the five supported skins when they join.
        for b in w.bosses.iter_mut() {
            *b.boss_skin = (*b.id - 1) % 5;
        }
        if spread {
            network_live::spread_bosses(&mut w);
        }
        let mut enc = SnapshotEncoder::default();
        let mut dec = SnapshotDecoder::default();
        let mut guest = GuestBase::default();
        for tick in 0..=480 {
            let b = w.bosses.row(0);
            println!(
                "motion12={}",
                serde_json::json!([
                    spread,
                    tick,
                    b.boss_pos.x,
                    b.boss_pos.y,
                    b.boss_dash_cooldown,
                    b.boss_invulnerable_timer,
                    b.boss_health.current
                ])
            );
            if tick % 2 == 0 {
                let s = WorldSnapshot::from_frame_for(&w.replication_frame(), tick / 2, Some(1));
                let raw = postcard::to_stdvec(&s).unwrap();
                let t = Instant::now();
                let full = enc.encode(&s).unwrap();
                let full_ns = t.elapsed().as_nanos() as u64;
                let full_bytes = wire(full.len());
                let t = Instant::now();
                let decoded = dec.decode(full).unwrap();
                let decode_ns = t.elapsed().as_nanos() as u64;
                assert_eq!(postcard::to_stdvec(&decoded).unwrap(), raw);
                let mut delta_ns = 0;
                let mut read_ns = decode_ns;
                let mut delta_bytes = full_bytes;
                if tick % 40 == 0 {
                    guest.key = Some((s.sequence, raw.clone()));
                } else {
                    let (seq, base) = guest.key.as_ref().unwrap();
                    let t = Instant::now();
                    let packet = difference(base, *seq, postcard::to_stdvec(&s).unwrap()).unwrap();
                    delta_ns = t.elapsed().as_nanos() as u64;
                    let t = Instant::now();
                    let restored = guest.decode(&mut dec, &packet).unwrap();
                    if wire(packet.len()) < full_bytes {
                        read_ns = t.elapsed().as_nanos() as u64;
                        delta_bytes = wire(packet.len());
                    }
                    assert_eq!(postcard::to_stdvec(&restored).unwrap(), raw);
                }
                let mut q = s.clone();
                let t = Instant::now();
                let (error, count) = quantize(&mut q);
                let data = enc.encode(&q).unwrap();
                let q_ns = t.elapsed().as_nanos() as u64;
                let q_bytes = wire(data.len());
                let t = Instant::now();
                let restored = dec.decode(data).unwrap();
                let q_read = t.elapsed().as_nanos() as u64;
                assert_eq!(
                    postcard::to_stdvec(&restored).unwrap(),
                    postcard::to_stdvec(&q).unwrap()
                );
                assert!(error <= 0.177);
                let mut far = s.clone();
                let focus = w.bosses.boss_pos[0];
                let mut removed_visible = 0;
                far.mobs.retain(|m| {
                    let d = vec2(m.pos.x, m.pos.y) - focus;
                    let keep = d.length_squared() <= 800. * 800. || m.id % 2 == 0;
                    if !keep && d.x.abs() <= 2560. && d.y.abs() <= 1440. {
                        removed_visible += 1;
                    }
                    keep
                });
                let far_bytes = wire(enc.encode(&far).unwrap().len());
                println!(
                    "codec12={}",
                    serde_json::json!({"spread":spread,"tick":tick,"bytes":[full_bytes,delta_bytes,q_bytes,far_bytes],
                    "enc_ns":[full_ns,full_ns+delta_ns,q_ns],"dec_ns":[decode_ns,read_ns,q_read],
                    "max_error":error,"positions":count,"visible_removed":removed_visible,"projectiles":s.projectiles.len()})
                );
            }
            if tick < 480 {
                let movement = [Vec2::X, Vec2::Y, -Vec2::X, Vec2::ZERO][(tick as usize / 24) % 4];
                step_match(
                    &mut w,
                    Some(BossInput {
                        movement,
                        aim: Vec2::X,
                        dash: tick % 90 == 10,
                    }),
                    |_| {},
                )
                .unwrap();
            }
        }
    }
}
