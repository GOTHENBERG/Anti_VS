"""Build an observed copy of the ECS-1.1 AoS snapshot and run the two fixtures."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
import zipfile

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
BASE = ROOT / "scratch/audit-ecs-1.1-20261204"
ARCHIVE_HASH = "842f2e792e479dd8c4aae2ce95cefb0c09e7bc5f4436d694f9ac6db36326746f"


def sha(path):
    with path.open("rb") as stream:
        return hashlib.file_digest(stream, "sha256").hexdigest()


def prepare(source):
    archive = BASE / "source.zip"
    assert sha(archive) == ARCHIVE_HASH
    with zipfile.ZipFile(archive) as bundle:
        bundle.extractall(source)

    def insert(file, anchor, code, after=False):
        path = source / "src" / file
        data = path.read_bytes()
        eol = b"\r\n" if b"\r\n" in data else b"\n"
        key = anchor.encode()
        assert data.count(key) == 1, (file, anchor)
        block = code.encode().replace(b"\n", eol)
        path.write_bytes(data.replace(key, key + block if after else block + key))

    insert("ecs/world.rs", "pub const MAX_DIRECTOR_GRADE", '#[path = "lifecycle.rs"]\npub(crate) mod lifecycle;\n\n')
    shutil.copyfile(HERE / "lifecycle.rs", source / "src/ecs/lifecycle.rs")
    insert("core/random.rs", "impl Pcg32 {", """
    pub(crate) fn audit_words(&self) -> [String; 2] {
        [format!("{:016x}", self.state), format!("{:016x}", self.inc)]
    }
""", True)
    insert("ecs/components/combat.rs", "impl StatusEffects {", """
    pub(crate) fn audit_internal(&self) -> serde_json::Value {
        serde_json::json!({"burn_owner":self.burn_boss_id,"poison_owner":self.poison_boss_id,
            "burned_this_tick":self.burned_this_tick})
    }
""", True)
    insert("main.rs", '    if args.get(1).map(String::as_str) == Some("--audit-balance")', """
    if args.get(1).map(String::as_str) == Some("--audit-mob-lifecycle") {
        ecs::world::lifecycle::run();
        return;
    }
""")
    insert("replay.rs", "        Ok(Self {", "        crate::ecs::world::lifecycle::checkpoint(&world);\n")
    insert("replay.rs", "        let tick = world.simulation_tick;", "        crate::ecs::world::lifecycle::checkpoint(world);\n")

    def event(file, anchor, payload, after=False):
        code = '\n        println!("{}", serde_json::json!({' + payload + '}));\n'
        insert(file, anchor, code, after)

    event("content/mobs.rs", "world.mobs.push(spawn.create(id, None, clamped_pos, is_elite));",
          '"event":"spawn","id":id,"tier":tier,"pos":clamped_pos.to_array(),"slot":world.mobs.len()-1,"rng":crate::core::random::game_rng_state().audit_words()', True)
    combat = "ecs/systems/combat.rs"
    event(combat, "let applied = mob.health.take_attributed_damage(actual_dmg, &mut mob.last_hit_boss_id, owner_id);",
          '"event":"projectile_hit","id":mob.id,"slot":idx,"projectile":proj.id,"hp":mob.health.current,"applied":applied,"owner":owner_id', True)
    event(combat, "let applied = mob.health.take_attributed_damage(actual_dmg, &mut mob.last_hit_boss_id, packet.owner_boss_id);",
          '"event":"queued_hit","id":mob.id,"captured_slot":index,"hp":mob.health.current,"applied":applied,"owner":mob.last_hit_boss_id', True)
    event(combat, "                let killer_id = mob.last_hit_boss_id;",
          '"event":"death","id":mob.id,"hp":mob.health.current,"owner":mob.last_hit_boss_id')
    event(combat, "                false //", '"event":"drop_roll","id":mob.id,"magnet":is_magnet,"xp":xp_value,"rng":crate::core::random::game_rng_state().audit_words()')
    event(combat, "if world.mobs.len() != prev_mob_len {", '"event":"compacted","ids":world.mobs.iter().map(|m|m.id).collect::<Vec<_>>()', True)
    insert(combat, "    world.gems.append(&mut scratch.dropped_gems);", """
    for g in &scratch.dropped_gems {
        println!("{}", serde_json::json!({"event":"publish_drop","gem":crate::ecs::world::lifecycle::gem(g)}));
    }
""")


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("output", type=Path, help="new directory for this run")
    args = parser.parse_args()
    out = args.output.resolve()
    out.mkdir(parents=True)
    source = out / "source"
    prepare(source)
    target = Path(os.environ.get("CARGO_TARGET_DIR", out / "target")).resolve()
    env = {**os.environ, "RAYON_NUM_THREADS": "8", "CARGO_TARGET_DIR": str(target)}
    commands = []

    def run(command, log):
        commands.append(list(map(str, command)))
        with (out / log).open("wb") as stdout:
            subprocess.run(command, cwd=source, env=env, stdout=stdout, check=True,
                           stderr=subprocess.STDOUT)

    run(["cargo", "build", "--locked", "--release", "--features", "allocation-profile"], "build.log")
    exe = out / "Anti_VS-lifecycle.exe"
    shutil.copyfile(target / "release/Anti_VS.exe", exe)
    run([exe, "--audit-replay", "headless", out / "stock.json"], "stock-trace.jsonl")
    for n in (1, 2):
        run([exe, "--audit-mob-lifecycle"], f"run-{n}.jsonl")
    (out / "build.json").write_text(json.dumps(dict(archive_sha256=ARCHIVE_HASH, binary_sha256=sha(exe),
        commands=commands, cwd=str(source), cargo_target_dir=str(target), rayon_num_threads=8, seed=202,
        fixture_sha256=sha(HERE / "lifecycle.rs"), observer_sha256=sha(Path(__file__))), indent=2))
    from verify import verify
    verify(out)


if __name__ == "__main__":
    main()

