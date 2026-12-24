"""P6.AI1.director_altars: conditional, static current-column observations only."""
from hashlib import sha256
import csv
from io import StringIO
from collect_world import SIM, ROOT, require
import world_director_read as dispatch

S = dispatch.FILE
B = dispatch.BODY
ST = "src/ecs/structures.rs"
KIND = "src/content/structures.rs"
HP = "src/ecs/components/combat.rs"
PH = "P6.AI1.director_altars"
OWNER = "kernel.structures"
VEC = "ai.sensor.numeric_vectors"
SLOT = "ecs::structures::StructureTable::living_altar_slots"
MAX = "core::f32::<impl f32>::max"
PINS = {
    ST:"bfb3e3a27a14afeebf6bf7a104ab7bed8ec980c4aba2de84e230ea8829fde985",
    KIND:"c143623e7f9adb4b98d36e588478326959646f891f696a1c39195cd26efe3214",
    HP:"c284ce9a03e1f680117f9afceebf127a954a0ec2840b0506b0f4157727b046d2",
    **dispatch.PINS,
}
PINS_REG = {
    "systems_sha256":"c1e12f559a218ebec047ff1a3b536c35cb6447d4b003ed1a66383b72c0a30068",
    "data_sha256":"accbbee3f2883786d13977be7c514ea2b1043a36b0bcab04356a7f57dfc1a16b",
}
# Exact HIR spans. Each potential read counts once, not once per slot or profile.
CAPS = {(1230,29):("structures",""), (1231,16):("~structures",SLOT),
        (1233,19):("~structures.health[]",""), (1265,23):("~structures.health[]","")}
READS = {(1234,12):"health[].current",(1234,25):"health[].max",(1237,19):"pos[]",
         (1264,24):"pos[]",(1269,30):"health[].current",(1269,43):"health[].max"}


def sources(root=ROOT):
    return {p:(root/p).read_text(encoding="utf8") for p in PINS}


def guard(src, rules, data, registry, phases, owners):
    for path,digest in PINS.items():
        require(sha256(src[path].encode()).hexdigest()==digest,"altar source drift "+path)
    for p in (ST,KIND,dispatch.TABLE):
        require(rules["sources"].get(p)==PINS[p],"missing slot implementation pin "+p)
    require(all(rules[k]==v for k,v in PINS_REG.items()),"registry snapshot drift")
    physical,=[v for v in data["physical_storage"] if v["storage_type"]=="StructureTable"]
    layout=[""]+src[ST].splitlines()
    columns=[layout[i].strip().removesuffix(",") for i in (*range(8,19),21,22)]
    require(columns==physical["column_root_types"] and physical["physical_columns"]==13
            and physical["owner_authority"]==dispatch.WORLD+":446"
            and physical["current_family"]==OWNER and owners["structures"]==OWNER
            and {"pos: Vec2","health: Health","structure_type: u8"}<=set(columns),
            "StructureTable physical layout")
    structures,=[v for v in data["datasets"] if v["id"]==OWNER]
    require(structures["classification"]=="authoritative" and
            structures["owner_key_lifetime"]=="World.structures ID, build to combat destruction; contributor set keyed stable structure ID",
            "structure lifetime")
    st,=[v for v in registry["authority_resources"] if v["id"]=="st"]
    require(st["dataset"]==OWNER and st["owner"]=="StructureTable"
            and st["type"]=="id:usize/pos:Vec2/radius:f32/kind:u8/Health/active:bool+timers",
            "wrong StructureTable columns")
    for ds in (OWNER,VEC):
        join,=[v for v in registry["dataset_system_join"] if v["dataset"]==ds]
        require(join["systems"].count(PH)==1,"missing reciprocal ownership "+ds)
    r=phases[PH]
    require(r["checkpoint"]=="P6" and r["source_epoch"]=="current narrow living structure columns and focus"
            and r["cfg"]==phases[dispatch.P6+"gate"]["cfg"]
            and r["source_refs"]==[f"{S}:{n}" for n in (1230,1253,1276)]
            and set(r["reads"])=={"director.obs.focus","world.structure.pos","world.structure.health","world.structure.kind"}
            and r["writes"]==["director.obs.altars"] and set(r["resources"])=={OWNER,VEC}
            and r["order"]==r["reduction"]=="strict comparison preserves source first-selection ties; fold order fixed."
            and "director.obs.focus" in phases[dispatch.P6+"focus"]["writes"]
            and not any(x.startswith("world.structure.") for k in ("gate","focus") for x in phases[dispatch.P6+k]["writes"]),
            "P6 branch/order/mask drift")
    # Source bytes are fixed above. These assertions make the reviewed
    # invariants explicit and reject independently mutated transition rules.
    def anchor(path,n,fragment):
        require(fragment in src[path].splitlines()[n-1],f"slot guard {path}:{n}")
    anchor(dispatch.WORLD,446,"pub structures: super::structures::StructureTable,")
    anchor(dispatch.TABLE,9,"type Target = [T];")
    anchor(dispatch.TABLE,12,"&self.0")
    anchor(dispatch.TABLE,34,"$copy: $crate::ecs::table::Column<$copy_ty>")
    anchor(dispatch.TABLE,35,"$borrow: $crate::ecs::table::Column<$borrow_ty>")
    anchor(HP,22,"pub current: f32")
    anchor(HP,23,"pub max: f32")
    anchor(HP,32,"self.current > 0.0")
    anchor(KIND,53,"altar_tier_from_structure_type(structure_type).is_some()")
    anchor(ST,36,"fn living_altar_slots(&self) -> impl Iterator<Item = usize> + '_")
    anchor(ST,37,"self.structure_type.iter().enumerate().filter_map(|(slot, &kind)|")
    anchor(ST,38,"(crate::content::structures::is_altar_structure_type(kind)")
    anchor(ST,39,"&& self.health[slot].is_alive()).then_some(slot)")
    for n,text in (
        (1224,"let mut nearest: [Option<(usize, f32)>; 4] = [None; 4];"),
        (1230,"let structures = &world.structures;"),(1231,"for idx in structures.living_altar_slots() {"),
        (1233,"let hp = &structures.health[idx];"),(1234,"if hp.current < hp.max * 0.99 {"),
        (1237,"let pos = structures.pos[idx];"),(1238,"let d_sq = pos.distance_squared(boss_pos);"),
        (1239,"if d_sq < closest_altar_dist_sq {"),(1240,"closest_altar_dist_sq = d_sq;"),
        (1241,"closest_altar_pos = pos;"),(1244,"for slot in 0..4 {"),(1245,"let replace = match nearest[slot] {"),(1246,"None => true,"),
        (1247,"Some((_, best_d)) => d_sq < best_d,"),(1249,"if replace {"),
        (1250,"for k in (slot + 1..4).rev() {"),(1251,"nearest[k] = nearest[k - 1];"),
        (1253,"nearest[slot] = Some((idx, d_sq));"),(1254,"break;"),
        (1260,"for i in 0..4 {"),(1261,"let base = 19 + i * 5;"),(1262,"if let Some((idx, _)) = nearest[i] {"),
        (1263,"obs[base] = 1.0;"),(1264,"let diff = structures.pos[idx] - boss_pos;"),(1265,"let hp = &structures.health[idx];"),
        (1269,"obs[base + 4] = (hp.current / hp.max.max(1.0)).clamp(0.0, 1.0);"),
        (1270,"} else {"),(1271,"obs[base + 3] = 1.0;")):
        require(src[S].splitlines()[n-1].strip()==text,"source guard "+str(n))


def verify_altars(sites, phases, owners, data, registry, rules, profiles, src, pending):
    """Call after production read_registry/check_registry, only for ordinary P6.
    Delegate existing source-pinned dispatch, typed call and DAG checks; do not
    merge the economy payload returned by that checker into this evidence.
    """
    guard(src,rules,data,registry,phases,owners)
    _,economy=dispatch.verify_director(sites,phases,owners,data,registry,rules,profiles,src)
    require(len(economy)==22,"director entry guard")
    tags=profiles|{x.lower() for x in profiles}
    scope=[s for s in sites if (s.target,s.file,s.body)==(SIM,S,B) and 1230<=s.line<=1276]
    by_place={(s.line,s.column):s for s in scope}
    require(len(by_place)==len(scope)==10 and by_place.keys()==(READS.keys()|CAPS.keys()),
            "missing or ambiguous altar scope")
    buf=StringIO()
    wr=csv.writer(buf,delimiter="\t",lineterminator="\n")
    wr.writerow([*scope[0]._fields,"status","path","epoch","phase","dataset","mask","profiles"])
    links={}
    for key,s in sorted(by_place.items()):
        require(not s.expanded and sites[s]==tags,"cfg drift at "+str(key))
        if key in CAPS:
            require(s.mode=="borrow" and (s.place,s.call)==CAPS[key],"slot receiver "+str(key))
            row=("review-capability","reference or iterator only","-","-","-","-")
        else:
            require(s.mode=="read" and s.place=="~structures."+READS[key]
                    and s.call==(MAX if key==(1269,43) else "") and s in pending
                    and s not in economy,"unresolved/stale terminal "+str(key))
            mask="world.structure."+READS[key].partition("[")[0]
            phase_guard="living_altar_slots -> idx"
            if s.line>=1260:
                phase_guard+=" -> strict-< ordered insertion -> Some((idx,_))"
            row=("conditional-read",phase_guard,"same-current-shared-slot",PH,OWNER,mask)
            links[s]={(PH,OWNER)}
        wr.writerow([*s,*row,"64/64"])
    require(len(links)==6,"review terminal count")
    return buf.getvalue(),links
