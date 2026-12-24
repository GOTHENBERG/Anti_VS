"""P3.f1.director_intent: reads of the original first DirectorRef only.

Inspect the actual Authority call and packed by-value layout. The typed alias
passed as a whole to try_summon_squad is a forwarding site, not evidence that
this operation consumed all (or any particular) Director columns. Action names
denote the current settings binding, not mandatory physical keys: PageNext/1-3
default to Tab/1-3, slots to QWERASDF, Grade1-3 to Z/X/C, and MaxBatch/AltarMode
to left Shift/Ctrl. Only at their default binding do these last two accept the
right-hand modifier as an alternate. A rebound key is not its old default.
"""
import csv
from hashlib import sha256
from io import StringIO
import json
from pathlib import Path

APP = "Anti_VS"
MAIN = "src/main.rs"
MENU = "src/render/main_menu.rs"
PREFS = "src/render/main_menu/preferences.rs"
WORLD = "src/ecs/world.rs"
TABLE = "src/ecs/table.rs"
DECL = "src/ecs/directors.rs"
BODY = "handle_player_input"
CALLER = "run_game::{closure#0}"
FIRST = "anti_vs_sim::ecs::directors::DirectorTable::first"
P2 = "P2.frame.director_intent"
P3 = "P3.f1.director_intent"
OWNER = "kernel.director"
QUEUE = "game.command.envelopes"
SITE_SHA = "f0ac2f7da91cf0e594f9e49de1a26e8f3d2b3fa28e7d4afde383d0f31eefb5b5"
SOURCE_PINS = {
    MAIN: "0fed85a0e1d82748bb8942bf7126b2429e21b0ffd333c0d12b97a4acadaa872d",
    WORLD: "d0678c2b5a3fe78242ca66da0a0f47a855a00d19b3a8da92cf072d9fb59591d8",
    TABLE: "8e3735f81f1be6f5b5ed34fdcf1c1fbd0fcf8ca087f43741c879e0755aa6ec2c",
    DECL: "3ab1ab16eb6d8e7fa2b4bba685758284681e0bce2d7af8c3b035514674f02e61",
}
# Input configuration describes guards only, not World storage or new permissions.
CONFIG_PINS = {
    MENU: "769c6b609b7290c60dbc80745597c632354a0fde5cb1784f76bf02024d36557c",
    PREFS: "6642006f5a4faeea607adc95c1da43727e2833d2c2ff154cb96b39c30bc78850",
}
PHASE_PINS = {
    P2: "266547a4eedb44938b3c7fd370be9e0839566c2d7919e4ef9acc29eb1cbbc599",
    P3: "890b606ddc5a073905829396d82b50f0a03085bf01ed826284e42cc9cb7e8e3d",
}
# Columns map to source-ordered expressions, not numbers of runtime events.
# Action labels are logical; the reported context is conditional, not a trace.
ENTRY_GUARD = "ordinary running Authority Director, pause_open false, Some(first); "
READS = {
    1552: (30, "mob_page", "PageNext pressed: next_page from initial page"),
    1553: (68, "id", "PageNext pressed: SetMobPage(next_page)"),
    1556: (68, "id", "Page1 pressed: SetMobPage(0)"),
    1559: (68, "id", "Page2 pressed: SetMobPage(1)"),
    1562: (68, "id", "Page3 pressed: SetMobPage(2)"),
    1570: (35, "mob_page", "!AltarMode, pressed MOB_SLOTS action: initial page == 2"),
    1573: (42, "mob_page", "!AltarMode, pressed MOB_SLOTS action, initial page != 2: tier offset"),
    1577: (87, "id", "!AltarMode, pressed MOB_SLOTS action, tier>0, MaxBatch: SpawnSquadMax"),
    1588: (89, "id", "!AltarMode, Grade1 pressed, MaxBatch: UpgradeDirectorGradeMax(0)"),
    1590: (86, "id", "!AltarMode, Grade1 pressed, !MaxBatch: UpgradeDirectorGrade(0)"),
    1595: (89, "id", "!AltarMode, Grade2 pressed, MaxBatch: UpgradeDirectorGradeMax(1)"),
    1597: (86, "id", "!AltarMode, Grade2 pressed, !MaxBatch: UpgradeDirectorGrade(1)"),
    1602: (89, "id", "!AltarMode, Grade3 pressed, MaxBatch: UpgradeDirectorGradeMax(2)"),
    1604: (86, "id", "!AltarMode, Grade3 pressed, !MaxBatch: UpgradeDirectorGrade(2)"),
}
UNBOUND = {
    1544: (24, "param-ref", "*", "", "formal", "&World, no body operation"),
    1546: (35, "borrow", "directors", FIRST, "HOLD", "first(): optional packed row receiver, not a terminal"),
    1579: (46, "read", "~directors[]", "try_summon_squad", "HOLD",
           ENTRY_GUARD + "!AltarMode, pressed MOB_SLOTS action, tier>0, !MaxBatch: whole copy passed to helper; not field effects"),
}
NORMAL = frozenset(f"N{i:02}" for i in range(64))
ORDINARY = frozenset(f"N{i:02}" for i in range(64) if i % 32 < 24)


def need(condition, message):
    if not condition:
        raise ValueError(message)


def unique(items, key, value):
    rows = [r for r in items if r[key] == value]
    need(len(rows) == 1, "missing/duplicate: " + value)
    return rows[0]


def digest(value):
    return sha256(json.dumps(value, sort_keys=True, separators=(",", ":")).encode()).hexdigest()


def sources(root):
    return {path: (Path(root) / path).read_text(encoding="utf-8") for path in (*SOURCE_PINS, *CONFIG_PINS)}


def check_contract(src, phases, owners, data, registry, rules):
    for path, pin in SOURCE_PINS.items():
        need(sha256(src[path].encode()).hexdigest() == pin, "source drift: " + path)
        if path != MAIN or path in rules["sources"]:
            need(rules["sources"].get(path) == pin, "source registry drift: " + path)
    for path, pin in CONFIG_PINS.items():
        need(sha256(src[path].encode()).hexdigest() == pin, "input configuration drift: " + path)
        if path in rules["sources"]:
            need(rules["sources"][path] == pin, "source registry drift: " + path)
    for path, parts in {
        MAIN: {74: '#[cfg(feature = "qa-panel")]', 76: "qa::start();",
               79: '#[cfg(not(feature = "qa-panel"))]', 218: "run_game(args)",
               453: "let pause_open = !show_main_menu && (is_paused || scene.paused());",
               774: "let is_running = !is_game_over", 788: "let allow_play_input = is_running && !pause_open;",
               789: "if allow_play_input {", 791: "GameRole::Director =>",
               792: "PlayScene::Authority(world, _) = &scene { handle_player_input(world, &mut *net_driver.lock(), &menu.settings);",
               1544: "settings: &crate::render::main_menu::PlayerSettings)",
               1546: "Some(director) = world.directors.first()",
               1547: "settings.down(Hotkey::MaxBatch)", 1548: "settings.down(Hotkey::AltarMode)",
               1551: "settings.pressed(Hotkey::PageNext)", 1565: "if !is_ctrl {",
               1568: "for (i, action) in MOB_SLOTS.into_iter().enumerate()",
               1569: "if settings.pressed(action)", 1579: "try_summon_squad(director, tier, driver);",
               1611: "fn try_summon_squad(director: crate::ecs::directors::DirectorRef<'_>,"},
        MENU: {8: "mod preferences;", 12: "use preferences::{Hotkey, MOB_SLOTS}",
               536: "fn parse_key_code(name: &str)"},
        PREFS: {26: "const fn default_key", 75: "pub(crate) const MOB_SLOTS",
                83: "self.hotkeys.get(action.id()).and_then(|key| parse_key_code(key)).unwrap_or(action.default_key())",
                87: "is_key_pressed(self.hotkey(action))", 92: "is_key_down(key) || alternate(action, key).is_some_and(is_key_down)",
                146: "if key != action.default_key() { return None; }",
                148: "Hotkey::MaxBatch => Some(KeyCode::RightShift)", 149: "Hotkey::AltarMode => Some(KeyCode::RightControl)"},
        WORLD: {423: "pub struct World {", 451: "pub directors: super::directors::DirectorTable,"},
        DECL: {4: "DirectorTable, DirectorState, DirectorRef, DirectorMut,", 5: "copy {",
               6: "id: u8,", 19: "mob_page: u8,"},
        TABLE: {39: "derive(Clone, Copy, Debug)", 40: "pub struct $row<'a>",
                41: "pub $first: $first_ty,", 42: "pub $copy: $copy_ty,",
                156: "$first: self.$first[index]", 157: "$copy: self.$copy[index]",
                173: "(index < self.len()).then(|| self.row(index))", 180: "self.get(0)"},
    }.items():
        lines = src[path].splitlines()
        for n, part in parts.items():
            need(part in lines[n-1], f"route/layout: {path}:{n}")
    for name, pin in PHASE_PINS.items():
        phase = unique(registry["systems"], "id", name)
        need(phases[name] == phase and digest(phase) == pin, "phase/epoch/route drift: " + name)
        joins = [r["dataset"] for r in registry["dataset_system_join"] for s in r["systems"] if s == name]
        need(sorted(joins) == sorted(phase["resources"]) == sorted((QUEUE, OWNER)), "reciprocal phase")
        for ds in (QUEUE, OWNER):
            need(unique(registry["dataset_system_join"], "dataset", ds)["systems"].count(name) == 1,
                 "reciprocal dataset: " + ds)
    leaf = phases[P3]
    need({"director.id", "director.mob_page"} <= set(leaf["reads"])
         and leaf["writes"] == ["owned.typed_command_fifo"], "intent only")
    director = unique(data["datasets"], "id", OWNER)
    queue = unique(data["datasets"], "id", QUEUE)
    storage = unique(data["physical_storage"], "id", "storage.DirectorTable")
    types = storage["column_root_types"]
    need(owners["directors"] == storage["current_family"] == OWNER
         and storage["storage_type"] == "DirectorTable" and storage["owner_authority"] == WORLD + ":451"
         and director["related_physical_storage_ids"] == [storage["id"]]
         and director["owner_key_lifetime"] == "World.directors table, match role, not per-boss input"
         and director["classification"] == "authoritative"
         and queue["classification"] == "typed scalar boundary exception + queue owner elsewhere"
         and len(types) == storage["physical_columns"] == 19
         and types[0] == "id: u8" and types[13] == "mob_page: u8"
         and len({s.split(":")[0] for s in types}) == 19, "owner/storage/snapshot drift")


def typed_body(sites, profiles):
    expected = set(NORMAL) | {t.lower() for t in NORMAL}
    need(set(profiles) == NORMAL, "profile matrix")
    calls = [s for s in sites if s.target == APP and s.call == BODY]
    need(len(calls) == 1 and tuple(calls[0]) ==
         (APP, MAIN, CALLER, 792, 90, False, "borrow", "*", BODY) and sites[calls[0]] == expected,
         "no unique typed Authority call")
    selected = [s for s in sites if s.target == APP and
                (s.body == BODY or s.file == MAIN and 1544 <= s.line <= 1609)]
    seen, raw = {}, []
    for s in sorted(selected):
        n = s.line
        need(n not in seen and n in READS.keys() | UNBOUND.keys(), "unreviewed position")
        if n in READS:
            c, field, _ = READS[n]
            mode, place, call = "read", "~directors[]." + field, ""
        else:
            c, mode, place, call = UNBOUND[n][:4]
        need(tuple(s) == (APP, MAIN, BODY, n, c, False, mode, place, call) and sites[s] == expected,
             f"wrong typed site or cfg: {n}")
        raw.append((s[3:], sorted(sites[s]), []))
        seen[n] = s
    need(set(seen) == READS.keys() | UNBOUND.keys() and digest(raw) == SITE_SHA, "raw site provenance")
    return seen


def verify_player_input(sites, phases, owners, data, registry, rules, profiles, src):
    check_contract(src, phases, owners, data, registry, rules)
    body = typed_body(sites, profiles)
    out, links = StringIO(), {}
    w = csv.writer(out, delimiter="\t", lineterminator="\n")
    w.writerow(["target","file","body","line","column","expanded","mode","place","call",
                "compiled_normal/test","eligible_normal","caller","phase","dataset","mask",
                "direction","type","status","guard_or_boundary"])
    for n, s in sorted(body.items()):
        if n in READS:
            c, field, guard = READS[n]
            need(src[MAIN].splitlines()[n-1][c-1:].startswith("director." + field), "source span")
            links[s] = {(P3, OWNER)}
            binding = P3, OWNER, "director." + field, "R", "u8", "conditional-pre-step-row0", ENTRY_GUARD + guard
        else:
            binding = "-", "-", "-", "-", "-", *UNBOUND[n][4:]
        w.writerow([*s, "64/64", len(ORDINARY), P2, *binding])
    need(len(links) == 14 and all(s.mode == "read" and not s.call for s in links), "terminal scope")
    return out.getvalue(), links
