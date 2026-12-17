//! Frozen policy identity, not live model exports or pointers.
use super::Fields;
use crate::ai::models::BossModel;

fn floats(bytes: &mut Vec<u8>, values: &[f32]) {
    bytes.extend_from_slice(&(values.len() as u64).to_le_bytes());
    for value in values { bytes.extend_from_slice(&value.to_bits().to_le_bytes()); }
}

pub(super) fn capture(out: &mut Fields, model: Option<&BossModel>) {
    out.flag("resources.boss_model.present", model.is_some());
    let Some(BossModel {
        version, model_version, fitness_version, generation, fitness, avg_survival_time,
        total_synapses, neural_net, mob_repulsion_weight, gem_attraction_weight,
        altar_siege_aggression, sniper_hunt_aggression, wall_repel_weight, dash_danger_threshold,
        retreat_hp_threshold, sniper_engage_min_count, weapon_priorities, passive_priorities,
        combo_archetype_weights, synergy_seeking_weight,
    }) = model else { return; };
    let p = "resources.boss_model";
    out.text(format!("{p}.version"), version);
    out.u32(format!("{p}.model_version"), *model_version);
    out.u32(format!("{p}.fitness_version"), *fitness_version);
    out.u32(format!("{p}.generation"), *generation);
    out.bits(format!("{p}.fitness"), *fitness);
    out.bits(format!("{p}.avg_survival_time"), *avg_survival_time);
    out.index(format!("{p}.total_synapses"), *total_synapses);
    out.bits(format!("{p}.mob_repulsion_weight"), *mob_repulsion_weight);
    out.bits(format!("{p}.gem_attraction_weight"), *gem_attraction_weight);
    out.bits(format!("{p}.altar_siege_aggression"), *altar_siege_aggression);
    out.bits(format!("{p}.sniper_hunt_aggression"), *sniper_hunt_aggression);
    out.bits(format!("{p}.wall_repel_weight"), *wall_repel_weight);
    out.index(format!("{p}.dash_danger_threshold"), *dash_danger_threshold);
    out.bits(format!("{p}.retreat_hp_threshold"), *retreat_hp_threshold);
    out.index(format!("{p}.sniper_engage_min_count"), *sniper_engage_min_count);
    out.bits(format!("{p}.synergy_seeking_weight"), *synergy_seeking_weight);
    for (name, values) in [("weapon_priorities", weapon_priorities), ("passive_priorities", passive_priorities),
                           ("combo_archetype_weights", combo_archetype_weights)] {
        out.index(format!("{p}.{name}.count"), values.len());
        for (slot, value) in values.iter().copied().enumerate() {
            out.bits(format!("{p}.{name}[{slot}]"), value);
        }
    }
    out.flag(format!("{p}.neural_net.present"), neural_net.is_some());
    if let Some(net) = neural_net {
        // The packaged/frozen neural weights are an input identity, not rows of live World.
        // Hash each explicitly typed layer's shape and all f32 bits, no host layout or JSON floats.
        let (dims, layers) = net.observer_layers();
        for (slot, dim) in dims.into_iter().enumerate() {
            out.index(format!("{p}.neural_net.dim[{slot}]"), dim);
        }
        for (slot, (columns, weights, bias)) in layers.into_iter().enumerate() {
            out.index(format!("{p}.neural_net.layer[{slot}].columns"), columns);
            out.index(format!("{p}.neural_net.layer[{slot}].weights_count"), weights.len());
            out.index(format!("{p}.neural_net.layer[{slot}].bias_count"), bias.len());
            let mut encoded = (columns as u64).to_le_bytes().to_vec();
            floats(&mut encoded, weights);
            floats(&mut encoded, bias);
            out.text(format!("{p}.neural_net.layer[{slot}].content"), &crate::ai::content_hash_hex(&encoded));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ecs::observer::{first_difference, Barrier, Frame};
    use crate::ecs::world::World;

    #[test]
    fn one_frozen_policy_leaf_changes_its_decoded_logical_identity() {
        let mut world = World::seeded(13, true);
        world.boss_model = Some(BossModel::default());
        let cap = |w: &World| Frame::capture(w, Barrier::Initial, w.observer_stored_rng());
        let before = cap(&world);
        world.boss_model.as_mut().unwrap().retreat_hp_threshold = -0.0;
        let mid = cap(&world);
        world.boss_model.as_mut().unwrap().retreat_hp_threshold = 0.0;
        let after = cap(&world);
        let mismatch = first_difference(0, Some(&mid), Some(&after)).expect("bitwise signed zero");
        assert_eq!(mismatch.before.unwrap().path, "resources.boss_model.retreat_hp_threshold");
        assert_ne!(before.digest, after.digest);
    }
}

