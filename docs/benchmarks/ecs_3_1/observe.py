"""Run the ECS-1.2 fixture on an observed copy of the simulation."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys

ROOT = Path.cwd()
FIXTURE = ROOT / "docs/benchmarks/ecs_1_2"
sys.path.insert(0, str(FIXTURE))
from verify import audit_lifecycle, compare, rows


def sha(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def instrument(src):
    soa = (src / "src/ecs/mobs.rs").is_file()

    def insert(file, anchor, code, after=False):
        path = src / file
        data = path.read_text(encoding="utf-8")
        assert data.count(anchor) == 1, (file, anchor)
        data = data.replace(anchor, anchor + "\n" + code if after else code + "\n" + anchor)
        path.write_text(data, encoding="utf-8", newline="\n")

    world = "src/ecs/world.rs"
    combat = "src/ecs/systems/combat.rs"
    move = "src/ecs/systems/movement.rs"
    insert(world, "pub const MAX_DIRECTOR_GRADE", '#[path = "lifecycle.rs"]\npub mod lifecycle;')
    insert("src/core/random.rs", "impl Pcg32 {", '''
    pub(crate) fn audit_words(&self) -> [String; 2] {
        [format!("{:016x}", self.state), format!("{:016x}", self.inc)]
    }''', True)
    insert("src/ecs/components/combat.rs", "impl StatusEffects {", '''
    pub(crate) fn audit_internal(&self) -> serde_json::Value {
        serde_json::json!({"burn_owner":self.burn_boss_id,"poison_owner":self.poison_boss_id,
            "burned_this_tick":self.burned_this_tick})
    }''', True)
    fixture = (FIXTURE / "lifecycle.rs").read_text(encoding="utf-8")
    fixture = fixture.replace("use macroquad::prelude::", "use glam::").replace("pub(crate) fn run()", "pub fn run()")
    if soa:
        fixture = (fixture.replace("fn mob(m: &MobEntity)", "fn mob(m: crate::ecs::mobs::MobRef<'_>)")
                   .replace("MobEntity, ProjectileEntity", "ProjectileEntity")
                   .replace("w.mobs[1]", "w.mobs.row(1)").replace("w.mobs[2]", "w.mobs.row(2)"))
    grid_probe = '''
pub(crate) fn grid(w: &World, phase: &str) {
    let g = &w.spatial_grid;
    let mut cells = Vec::new();
    for p in [vec2(1200.0, 1100.0), vec2(1200.0, 1400.0), vec2(1200.0, 1700.0)] {
        let (cx, cy) = g.get_cell_coords(p).unwrap();
        let mut slots = Vec::new();
        g.for_each_in_cell(cx, cy, |i| { slots.push(i); true });
        cells.push(slots);
    }
    eprintln!("{}", json!({"tick":w.simulation_tick, "phase":phase, "cells":cells,
        "ids":w.mobs.iter().map(|m| m.id).collect::<Vec<_>>(), "grid_len":g.len(),
        "covers":g.covers_slice(&w.mobs, |m| m.pos)}));
}
'''
    if soa:
        grid_probe = grid_probe.replace("&w.mobs, |m| m.pos", "w.mobs.visible().positions(), |&pos| pos")
    (src / "src/ecs/lifecycle.rs").write_text(fixture + grid_probe, encoding="utf-8")
    insert("sim/headless.rs", "fn main() {", '''
    if std::env::args().nth(1).as_deref() == Some("--audit-mob-lifecycle") {
        anti_vs_sim::ecs::world::lifecycle::run();
        return;
    }''', True)

    def event(file, anchor, payload, after=False):
        insert(file, anchor, 'println!("{}", serde_json::json!({' + payload + '}));', after)

    event("src/content/mobs.rs", "world.mobs.push(spawn.create(id, None, clamped_pos, is_elite));",
          '"event":"spawn","id":id,"tier":tier,"pos":clamped_pos.to_array(),"slot":world.mobs.len()-1,"rng":crate::core::random::game_rng_state().audit_words()', True)
    credit = "mob.last_hit_boss_id" if soa else "&mut mob.last_hit_boss_id"
    event(combat, f"let applied = mob.health.take_attributed_damage(actual_dmg, {credit}, owner_id);",
          '"event":"projectile_hit","id":mob.id,"slot":idx,"projectile":proj.id,"hp":mob.health.current,"applied":applied,"owner":owner_id', True)
    event(combat, f"let applied = mob.health.take_attributed_damage(actual_dmg, {credit}, packet.owner_boss_id);",
          '"event":"queued_hit","id":mob.id,"captured_slot":index,"hp":mob.health.current,"applied":applied,"owner":mob.last_hit_boss_id', True)
    event(combat, "                let killer_id = mob.last_hit_boss_id;", '"event":"death","id":mob.id,"hp":mob.health.current,"owner":mob.last_hit_boss_id')
    event(combat, "                false //", '"event":"drop_roll","id":mob.id,"magnet":is_magnet,"xp":xp_value,"rng":crate::core::random::game_rng_state().audit_words()')
    event(combat, "if world.mobs.len() != prev_mob_len {", '"event":"compacted","ids":world.mobs.iter().map(|m|m.id).collect::<Vec<_>>()', True)
    insert(combat, "    world.gems.append(&mut scratch.dropped_gems);", '''
    for g in &scratch.dropped_gems {
        println!("{}", serde_json::json!({"event":"publish_drop","gem":crate::ecs::world::lifecycle::gem(g)}));
    }''')
    grid = 'crate::ecs::world::lifecycle::grid(world, "{}");'
    insert("src/ecs/systems/tick.rs", "    director::update_director(world, dt);", grid.format("tick_entry"))
    insert(move, "world.spatial_grid.rebuild_from_positions(&world.scratch.prev_mob_positions);", grid.format("movement_before"), True)
    insert(move, "        world.rebuild_spatial_grid();", grid.format("movement_after"), True)
    insert(combat, "if world.mobs.len() != prev_mob_len {", grid.format("compacted_before_repair"), True)
    insert(combat, "    // Призыв призраков", grid.format("after_deaths"))


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("output", type=Path)
    out = parser.parse_args().output.resolve()
    out.mkdir(parents=True, exist_ok=False)
    src = out / "source"
    files = []
    for name in ("src", "sim"):
        files.extend(p for p in (ROOT / name).rglob("*") if p.is_file())
    files.extend(ROOT / name for name in ("Cargo.toml", "Cargo.lock", "assets/flow/v_raw.bin", "data/blue_noise_256.bin"))
    hashes = {}
    for file in sorted(files):
        rel = file.relative_to(ROOT)
        dest = src / rel
        dest.parent.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(file, dest)
        hashes[rel.as_posix()] = sha(dest)
    (out / "sources.json").write_text(json.dumps(hashes, indent=2), encoding="utf-8")
    instrument(src)
    target = out / "target"
    env = {**os.environ, "CARGO_TARGET_DIR": str(target), "RAYON_NUM_THREADS": "8"}
    build = ["cargo", "build", "--locked", "--offline", "--release", "-p", "anti_vs_sim", "--no-default-features", "--bin", "anti_vs_headless"]
    with (out / "build.log").open("wb") as log:
        subprocess.run(build, cwd=src, env=env, check=True, stdout=log, stderr=subprocess.STDOUT)
    exe = target / "release/anti_vs_headless.exe"
    expected = FIXTURE / "golden.jsonl"
    for n in (1, 2):
        actual = out / f"run-{n}.jsonl"
        with actual.open("wb") as trace, (out / f"csr-{n}.jsonl").open("wb") as csr:
            subprocess.run([exe, "--audit-mob-lifecycle"], cwd=src, env=env, check=True, stdout=trace, stderr=csr)
        compare(rows(expected), rows(actual), "ECS-1.2")
        assert sha(actual) == sha(expected)
    assert sha(out / "csr-1.jsonl") == sha(out / "csr-2.jsonl")
    csr = rows(out / "csr-1.jsonl")
    assert len(csr) == 25
    assert [(r["tick"], r["phase"]) for r in csr if not r["covers"]] == [
        (1, "tick_entry"), (3, "compacted_before_repair"), (4, "tick_entry")]
    expected_cells = {1: [[0], [1], [2]], 3: [[0], [], [1]], 4: [[0], [2], [1]]}
    for r in csr:
        tick, phase = r["tick"], r["phase"]
        if tick == 1 and phase == "tick_entry":
            cells = [[], [], []]
        elif tick < 3 or (tick == 3 and phase != "after_deaths"):
            cells = expected_cells[1]
        elif tick == 3 or (tick == 4 and phase == "tick_entry"):
            cells = expected_cells[3]
        else:
            cells = expected_cells[4]
        assert r["cells"] == cells, r
    result = dict(head=subprocess.check_output(["git", "rev-parse", "HEAD"], cwd=ROOT, text=True).strip(),
                  sources_sha256=sha(out / "sources.json"), observer_sha256=sha(Path(__file__)),
                  build=build, exe_sha256=sha(exe), rayon_threads=8, seed=202,
                  records=len(rows(expected)), repeated_runs=2, trace_sha256=sha(expected),
                  csr_records=len(csr), csr_sha256=sha(out / "csr-1.jsonl"),
                  lifecycle=audit_lifecycle(rows(out / "run-1.jsonl")))
    (out / "verified.json").write_text(json.dumps(result, indent=2), encoding="utf-8")
    print(out / "verified.json")


if __name__ == "__main__":
    main()
