"""Five exact fresh World support-container/leaf initializers, not runtime effects."""
from hashlib import sha256
from collect_world import require
import world_scope_init as ingress

NAME = "world-support-init.tsv"
WORLD, BODY, BOTH = ingress.WORLD, ingress.BODY, ingress.BOTH
ROUTES = ingress.ROUTES
TYPE = "anti_vs_sim::ecs::world::World"
SP, CR, MOD = "src/core/spatial_grid.rs", "src/core/crowd.rs", "src/core/mod.rs"
COM, COOP = "src/ecs/systems/combat.rs", "src/ecs/systems/coop.rs"
PINS = {
    SP: "2f9abeb0c6d99bb06592e2b49c8efe3b4d4392657812f0bead9d61b1d4803d68",
    CR: "5e5650cb9e05b4bb188d95aa931cad314d3d64121bc4b1fabd83b42be5a7950b",
    MOD: "71db0ddf44a3cfe4b039835c773974c3298bbd68cd3ec60e3b0a1ccbb34b3981",
    COM: "a08aaa17cea92f92a81a5880dfa837eb35afbadcb4e2685c2dd97fc4b1583f88",
    COOP: "f45bc52ffb44d613b928dcdad292a4c292f3b330e6b9cce577bf5ccb6158bf53",
}
GRID, CROWD, ARC = "kernel.spatial-grid", "kernel.crowd-grid", "kernel.world.lightning"
FIFO, LINK = "sim.combat.damage_fifo", "kernel.coop.soul-link-and-revive"
TERMS = (
    (694, 433, "spatial_grid", "SpatialGrid", "SpatialGrid::new(crate::core::MAP_WIDTH, crate::core::MAP_HEIGHT)", GRID,
     "grid.spatial_grid", "World.derived", "SpatialGrid_index_versioned_by_producing_phase",
     "new DenseCsr on 25920x17280 / cell128 +4 padding; 207x139 counts/cursors, 28774 offsets; no indexed membership, rebuild or lifetime"),
    (695, 436, "crowd_grid", "crate::core::crowd::CrowdDensityGrid", "crate::core::crowd::CrowdDensityGrid::new(crate::core::MAP_WIDTH, crate::core::MAP_HEIGHT)", CROWD,
     "crowd.crowd_grid", "World.derived", "CrowdDensityGrid",
     "separate fresh 207x139 zeroed density/blurred/grad_x/grad_y/sat; empty active indices and sentinels, not clear/splat/gradients"),
    (697, 438, "lightning_arcs", "Vec<LightningArc>", "Vec::new()", ARC,
     "arc.lightning_arcs", "World", "lightning_arcs:Vec<LightningArc=(Vec2,Vec2,f32)>",
     "new zero arc rows; not emit/age/replicate, replace previous vector or old clear"),
    (707, 454, "damage_queue", "Vec<DamagePacket>", "Vec::new()", FIFO,
     "fifo.damage_queue", "World", "damage_queue:Vec<DamagePacket>",
     "new zero damage packets; not emit/take/drain, prior capacity reuse, nested packet accesses or scratch.damage_drains"),
    (712, 460, "soul_link_tension", "f32", "0.0", LINK,
     "link.soul_link_tension", "World", "soul_link_tension:f32",
     "new scalar zero only; not runtime solve, previous-World reset, revive_progress, boss revive or alive rows"),
)
# Reject a blanket current-phase grant even if the add-only registry has a
# valid resource join for the exact field. These names are never on these P2 slots.
BROAD = {
    "grid@retained", "grid@now", "crowd@now", "arc@now", "fifo@now", "link@now",
    "authority.grid", "authority.crowd", "authority.arc", "authority.fifo", "authority.link",
    "authority.scratch", "authority.boss_model", "authority.weights", "prior@now", "model@now",
}

def mask(leaf):
    return leaf + "@fresh_world_rhs"

def expected():
    return {ingress.key(n, f): {(p, ds) for p in ROUTES} for n, _, f, _, _, ds, *_ in TERMS}

def contract():
    return {"schema": "anti-vs-world-support-init/1", "source": WORLD, "body": BODY, "object_type": TYPE,
            "routes": {p: dict(epoch=e, route=r, guard=g) for p, (e,r,g) in ROUTES.items()},
            "terminals": {f"{n}:13": dict(field=f, decl=f"{WORLD}:{at}", physical_type=t, rhs=expr,
                                          operation="init", direction="W", dataset=ds, mask=mask(leaf))
                          for n, at, f, t, expr, ds, leaf, *_ in TERMS}}

def require_binding(site, pairs, tags):
    require(expected().get(site) == pairs and tags == BOTH, f"support-init wrong exact typed terminal/phase/owner: {site}")

def sources(root):
    src=ingress.sources(root)
    for p in PINS:
        f=(root/p).resolve()
        require(f.is_relative_to(root/"src"), "support-init source escape")
        src[p]=f.read_bytes()
    return src

def source_check(blobs):
    require(set(blobs)==ingress.PINS.keys()|PINS.keys() and
            all(sha256(blobs[p]).hexdigest()==d for p,d in PINS.items()),"support-init source pin drift")
    lines=ingress.source_check({p:blobs[p] for p in ingress.PINS})
    lines.update({p:blobs[p].decode("utf8").splitlines() for p in PINS})
    spans={
      WORLD:{374:"damage_drains: Vec::new()",395:"LightningArc = (Vec2, Vec2, f32)",624:"replace_replicated_arcs",
             696:"scratch: TickScratch::default()",715:"boss_model: None",785:"pub fn rebuild_spatial_grid"},
      ingress.PLAY:{41:"world.boss_model = model.cloned()"},
      ingress.HEAD:{164:"world.boss_model = Some("},
      MOD:{14:"MAP_WIDTH: f32 = 25920.0",15:"MAP_HEIGHT: f32 = 17280.0"},
      SP:{3:"CELL_SIZE: f32 = 128.0",24:"DEFAULT_SPATIAL_BACKEND: SpatialGridBackend = SpatialGridBackend::DenseCsr",
          102:"Self::new_with_backend(width, height, DEFAULT_SPATIAL_BACKEND)",106:"width / CELL_SIZE).ceil() as usize) + 4",
          107:"height / CELL_SIZE).ceil() as usize) + 4",116:"dense_len + 1",127:"entities: Vec::with_capacity(32768)",
          135:"csr_counts: vec![0; csr_len]",136:"csr_offsets: vec![0; csr_off_len]",137:"csr_cursors: vec![0; csr_len]",
          139:"csr_pending: Vec::new()",369:"fn rebuild_from_positions"},
      CR:{4:"spatial_grid::{SpatialGrid, CELL_SIZE}",40:"width / CELL_SIZE).ceil() as usize) + 4",
          41:"height / CELL_SIZE).ceil() as usize) + 4",48:"density: vec![0.0; total_cells]",
          49:"blurred: vec![0.0; total_cells]",50:"grad_x: vec![0.0; total_cells]",51:"grad_y: vec![0.0; total_cells]",
          52:"sat: vec![0.0; total_cells]",53:"active_indices: Vec::with_capacity(16384)",54:"min_active_cx: usize::MAX",
          55:"max_active_cx: 0",56:"min_active_cy: usize::MAX",57:"max_active_cy: 0",102:"fn splat_positions("},
      COM:{677:"take(&mut world.damage_queue)",678:"take(&mut world.scratch.damage_drains)"},
      COOP:{183:"world.soul_link_tension = 0.0;",227:"world.soul_link_tension = (max_tension",476:"fn update_revives_with_presentation"},
    }
    require(all(s in lines[f][n-1] for f,r in spans.items() for n,s in r.items()),"support-init source boundary drift")
    for n,at,f,t,expr,*_ in TERMS:
        field=lines[WORLD][at-1].strip().removeprefix("pub(in crate::ecs) ").removeprefix("pub ")
        require(field==f"{f}: {t}," and lines[WORLD][n-1]==" "*12+f"{f}: {expr},","support-init declaration/RHS drift "+f)
    return lines

def registry_check(phases,resources,owners,data,registry,rules,fields):
    require(rules.get("world_support_init")==contract(),"support-init exact schema/field/RHS/mask/phase drift")
    require(not set(ROUTES)&rules["phase"].keys() and "fresh_world_rhs" not in registry["editions"],
            "support-init cannot use generic phase or global epoch")
    one=ingress.one
    labels={mask(row[6]) for row in TERMS}
    require(all(not labels.intersection(r["reads"]+r["writes"]) for r in registry["systems"]),"support-init local masks must remain local")
    for p,(e,_,_) in ROUTES.items():
        node=one(registry["systems"],"id",p)
        file,refs=ingress.PHASE_REFS[p]
        require(node==phases.get(p) and node["checkpoint"]=="P2" and node["source_epoch"]==e and
                all(node["source_refs"].count(f"{file}:{n}")==1 for n in refs),"support-init registered phase/source/epoch drift")
        require(not BROAD.intersection(node["reads"]+node["writes"]),"support-init broad resource grants forbidden")
        for _,_,_,_,_,ds,*_ in TERMS:
            rev=one(registry["dataset_system_join"],"dataset",ds)
            require(node["resources"].count(ds)==rev["systems"].count(p)==1 and p not in rules["join"].get(ds,()),
                    "support-init missing/duplicate reciprocal owner "+p+":"+ds)
    for _,at,f,t,_,ds,leaf,owner,authority_type,_ in TERMS:
        alias=leaf.split(".")[0];r=one(registry["authority_resources"],"id",alias)
        require(resources.get(alias)==r and (r["owner"],r["dataset"],r["source"],r["line"],r["type"])==
                (owner,ds,WORLD,at,authority_type),"support-init exact authority resource drift "+f)
        require(owners.get(f)==ds and fields.get(f)==[t,at] and f not in rules["columns"] and leaf not in resources,
                "support-init exact typed physical field/owner drift "+f)
        row=one(data["datasets"],"id",ds)
        if ds==FIFO:
            require(row["source_symbol"]=="World.damage_queue" and row["rust_container"]=="Vec<DamagePacket> (AoS with tagged payload)",
                    "support-init distinct physical FIFO root drift")

def report(src):
    header="target file body line column expanded mode place call phase dataset mask field rhs source_epoch route guard effect source_sha256 decl_sha256"
    rows=[header.replace(" ","\t")]
    for n,at,f,t,expr,ds,leaf,_,_,meaning in TERMS:
        hh=tuple(sha256(src[WORLD][i-1].encode()).hexdigest() for i in (n,at))
        for p,route in ROUTES.items():
            rows.append("\t".join(map(str,(*ingress.key(n,f),p,ds,mask(leaf),f"World.{f}:{t}",expr,*route,meaning,*hh))))
    return "\n".join(rows)+"\n"

def resolve(*,sites,pending,units,tags,blobs,phases,resources,owners,data,registry,rules,linked,used,fields):
    src=source_check(blobs)
    registry_check(phases,resources,owners,data,registry,rules,fields)
    ingress.scope_check(sites,units,tags)
    ingress.raw_body(sites)
    approved=expected()
    witnesses={s:approved[s] for s in sites if s in approved}
    require(witnesses==approved,"support-init missing exact typed field")
    for site,pairs in witnesses.items():
        require_binding(site,pairs,sites[site])
        require(pending.get(site)=="init" and not linked.get(site) and site not in used,
                "support-init stale, overlapping or not pending")
    return report(src),witnesses
