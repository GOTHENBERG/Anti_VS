"""S01.3: the three scoped P1 Personal Skills readers that bind a VisibleMobs local."""
from hashlib import sha256
from collect_world import SIM, require
import world_personal_mob_views as direct

NAME = "world-personal-mob-local-views.tsv"
FILE, COOP, TICK, GRID = direct.FILE, direct.COOP, direct.TICK, direct.GRID
PHASE, BOTH = direct.PHASE, direct.BOTH
NEAR = "ecs::systems::skills::select_nearest_target"
CLUSTER = "ecs::systems::skills::select_cluster_density_target"
SKILLS = direct.BODY
GRIDCALL = "core::spatial_grid::SpatialGrid::"
ROUTE = direct.ROUTE
# Repeated callbacks, both caller alternatives and both values in the same
# physical dataset do not multiply the number of primary positions.
PROOFS = {
    (66,22): (NEAR, ":199 direct 380 or :201/:157 fallback 420; fallback for inactive crowd grid or no peak",
              ":69-79 query callback; finite ordered bounds and a visited cell; strict < min_dist_sq after HP",
              (("mv", ":70 Some(&pos) copies pos; no payload on get miss"),
               ("mh", ":71 after Some and valid HP index: combat:32 current>0"))),
    (121,30): (CLUSTER, ":201 max range 420; active crowd grid, peak found, spatial grid nonempty",
               ":125 two passes, 130 + cell_size*0.5 then 130; :135-143 query callback; <= query_r_sq after HP; empty/missing candidates may read no fields",
               (("mv", ":136 Some(&pos) copies pos in either pass; no payload on get miss"),
                ("mh", ":137 after Some and valid HP index: combat:32 current>0 in either pass"))),
    (1314,38): (SKILLS, ":213-216 cooldown due/reset; :1304 VampiricAura or SoulFeast",
                ":1307 SoulFeast radius 230; :1309 VampiricAura radius 140+10*level; both *aoe_mult; each retained-grid idx at :1315",
                (("mv", ":1316 -> :13 get hit copies pos before strict <; no payload on get miss"),
                 ("mi", ":1320 only after :1316 Some and valid ID index, same idx; combat:129-140 copies ID separately from slot into queued packet"))),
}
CONTEXT = (
    (TICK,direct.STEP,150,67,"borrow-mut","*",direct.LOOP),
    (COOP,direct.LOOP,331,88,"borrow-mut","*",SKILLS),
    (FILE,SKILLS,199,53,"borrow","*",NEAR),
    (FILE,SKILLS,201,60,"borrow","*",CLUSTER),
    (FILE,CLUSTER,157,27,"borrow","*",NEAR),
    (FILE,NEAR,69,11,"borrow","spatial_grid",GRIDCALL+"query_aabb_unique"),
    (FILE,CLUSTER,135,23,"borrow","spatial_grid",GRIDCALL+"query_aabb_unique"),
    (FILE,SKILLS,1312,27,"borrow","spatial_grid",GRIDCALL+"query_nearby_into"),
)

def key(n,c):
    return (SIM,FILE,PROOFS[n,c][0],n,c,False,"borrow","mobs",direct.VISIBLE)

def expected():
    return {key(n,c):{(PHASE,direct.FIELDS[short][0]) for short,_ in info[-1]}
            for (n,c),info in PROOFS.items()}

def require_binding(site,pairs,tags):
    want=expected()
    require(site in want and want[site]==pairs and tags==BOTH,
            f"wrong local Mob view route, owner, cfg or typed receiver: {site}")

def sources_ok(texts):
    # In addition to the shared pinned source proof, re-check the gates/order
    # unique to these locals. Fail closed before trusting stored reports.
    lines={p:t.splitlines() for p,t in texts.items()}
    checks={
        FILE: {
            13:"mobs.positions().get(slot).copied().filter(|pos| pos.distance_squared(center) < radius_sq)",
            62:"let mut min_dist_sq = max_range * max_range;",
            66:"let mobs = world.mobs.visible();", 67:"let positions = mobs.positions();",
            68:"let health = mobs.health();", 69:"world.spatial_grid.query_aabb_unique(boss_pos - pad, boss_pos + pad, |idx|",
            70:"if let Some(&pos) = positions.get(idx)", 71:"&& health[idx].is_alive()",
            74:"if d_sq < min_dist_sq {", 76:"nearest_target = Some(pos);",
            109:"if world.crowd_grid.is_active() {", 110:"if let Some((coarse_center, _, _)) = world.crowd_grid.find_peak_density_cell(",
            111:"if world.spatial_grid.is_empty() {", 112:"return Some(coarse_center);",
            119:"let expanded_rad = aoe_radius + world.crowd_grid.cell_size * 0.5;",
            121:"let mobs = world.mobs.visible();", 122:"let positions = mobs.positions();",
            123:"let health = mobs.health();", 125:"for step in 0..2 {",
            127:"(expanded_rad, expanded_rad * expanded_rad)", 129:"(aoe_radius, aoe_radius_sq)",
            135:"world.spatial_grid.query_aabb_unique(center - pad, center + pad, |m_idx|",
            136:"if let Some(&pos) = positions.get(m_idx)", 137:"&& health[m_idx].is_alive()",
            138:"&& pos.distance_squared(center) <= query_r_sq", 140:"sum_pos += pos;",
            141:"count += 1.0;", 153:"return Some(center);",
            157:"select_nearest_target(world, boss_pos, max_range)",
            199:"let tactical_target_pos = select_nearest_target(world, boss_pos, 380.0);",
            201:"let cluster_target_pos = select_cluster_density_target(world, boss_pos, 420.0, 130.0);",
            1304:"WeaponType::VampiricAura | WeaponType::SoulFeast => {",
            1305:"if weapon.kind == WeaponType::SoulFeast {", 1307:"(230.0, effective_damage * 1.4,",
            1309:"(140.0 + weapon.level as f32 * 10.0, effective_damage,",
            1311:"let aura_radius = radius * aoe_mult;",
            1312:"world.spatial_grid.query_nearby_into(boss_pos, aura_radius, &mut nearby_mobs);",
            1313:"let start = world.damage_queue.len();", 1314:"let mobs = world.mobs.visible();",
            1315:"for &idx in &nearby_mobs {", 1316:"if radial_position(mobs, idx, boss_pos, aura_radius * aura_radius).is_some() {",
            1317:"world.damage_queue.push(DamagePacket::mob(", 1318:"Some(0),",
            1319:"idx,", 1320:"mobs.ids()[idx],", 1327:"let end = world.damage_queue.len();",
        },
        GRID: {
            519:"fn visit_cell_unchecked<F>", 521:"F: FnMut(usize)", 528:"f(self.entities[curr as usize])",
            536:"f(self.entities[curr as usize])", 545:"f(e);",
            596:"self.visit_cell_unchecked(cx, cy, f);",
            601:"fn query_nearby_into", 604:"out.clear();", 605:"self.nearby_cell_bounds(pos, radius)",
            606:"self.extend_nearby_in_bounds(bounds, out);",
            739:"fn query_aabb_unique", 741:"F: FnMut(usize)",
            745:"if !min_pos.is_finite() || !max_pos.is_finite() || min_pos.x > max_pos.x || min_pos.y > max_pos.y",
            749:"self.visit_bounds_unique(bounds, &mut f);",
            765:"self.visit_cell_unique(cx, cy, &mut visited, f);", 773:"self.visit_cell_unchecked(cx, cy, f);",
        },
        COOP: {
            329:"if world.bosses.boss_health[actor].is_alive() {",
            330:"update_meditation_with_presentation", 331:"update_skills_with_presentation",
            333:"if actor == 0 {", 334:"update_world_structures_with_presentation",
        },
    }
    for path,anchors in checks.items():
        for n,needle in anchors.items():
            require(needle in lines[path][n-1],f"local Mob view gate {path}:{n}")
    for n,c in PROOFS:
        require(lines[FILE][n-1][c-1:].startswith("mobs.visible()"),
                f"local Mob view receiver {n}:{c}")
    direct.sources_ok(texts)

def registry_ok(phases,resources,owners,data,registry,rules,leaves):
    direct.registry_ok(phases,resources,owners,data,registry,rules,leaves)
    phase=phases[PHASE]
    require(phase["reads"].count("grid@retained")==1 and
            registry["editions"]["retained"].startswith("previously published derived grid;"),
            "local Mob view: wrong retained grid context")
    # Crowd gate is a source condition, not additional registry evidence.
    # No phase/owner credit is emitted for any grid or out-of-scope carrier.

def resolve(*,sites,pending,tags,texts,phases,resources,owners,data,registry,rules,linked,leaves,used):
    sources_ok(texts)
    registry_ok(phases,resources,owners,data,registry,rules,leaves)
    require(tags==direct.NORMAL,"local Mob view normal profile mask")
    def point(path,body,n,c,mode,place,call):
        identity=(SIM,path,body,n,c)
        found=[s for s in sites if s[:5]==identity]
        require(len(found)==1 and found[0][5:]==(False,mode,place,call) and sites[found[0]]==BOTH,
                f"wrong exact local Mob view context or cfg: {path}:{n}:{c}")
        return found[0]
    for entry in CONTEXT:
        point(*entry)
    report=["target\tfile\tbody\tline\tcolumn\texpanded\tmode\tplace\tcall\tdecision\tphase\towner\tmask\teffect\tfield\tlocator\tprofiles\troute\tcaller_gate\tconsumer_gate\tterminal\treceiver_line_sha256"]
    bindings={}
    for (n,c),(body,gate,inner,terminals) in sorted(PROOFS.items()):
        site=point(FILE,body,n,c,"borrow","mobs",direct.VISIBLE)
        require(pending.get(site)=="borrow" and site not in used and not linked.get(site),
                f"stale local Mob view receiver: {site}")
        pairs={(PHASE,direct.FIELDS[short][0]) for short,_ in terminals}
        require_binding(site,pairs,sites[site])
        bindings[site]=pairs
        for short,terminal in terminals:
            ds,field,locator,*_=direct.FIELDS[short]
            report.append("\t".join(map(str,(*site,"GO",PHASE,ds,short+"@now","conditional R",field,
                          f"{direct.WORLD}:{locator}","N00-63;n00-63",ROUTE,gate,inner,terminal,
                          sha256(texts[FILE].splitlines()[n-1].encode()).hexdigest()))))
    require(bindings==expected() and len(report)==7 and sum(map(len,bindings.values()))==5,
            "local Mob view exact position/terminal/phase-link counts")
    return "\n".join(report)+"\n",bindings
