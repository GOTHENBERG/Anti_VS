"""Wall2 exact candidate adapter. Static route, existing owner, no new masks."""
from hashlib import sha256
import csv
from io import StringIO
import tomllib

KIND="wall_preview_two"
NAME="world-wall-preview-two.tsv"
PHASE="P4.F2.build_preview"
DATASET="kernel.structures"
ROLE="sim.structure_layout"
EPOCH="current borrowed Authority scene with current UI placement and retained earlier camera"
F="src/content/structures.rs"
APP="src/main.rs"
BODY="content::structures::can_place_wall::{closure#0}"
CALLER="run_game::{closure#0}"
CALLEE="anti_vs_sim::content::structures::can_place_wall"
TERM_KEY=("anti_vs_sim",F,BODY)
CALL_KEY=("Anti_VS",APP,CALLER,920,52,False,"borrow","*",CALLEE)
CLICK_KEY=("Anti_VS",APP,CALLER,1146,43,False,"borrow","*",CALLEE)
TERMS=((344,19,"~structures.pos[]","Vec2","pos"),(345,20,"~structures.structure_type[]","u8","structure_type"))
TERMINALS=tuple((*TERM_KEY,line,col,False,"read",place,"") for line,col,place,_,_ in TERMS)
RADIUS=(*TERM_KEY,359,26,False,"read","~structures.radius[]","")
ALL_LEAVES=frozenset((*TERMINALS,RADIUS))
ORDINARY=frozenset(f"N{i:02}" for i in range(64))
TAGS=ORDINARY|frozenset(t.lower() for t in ORDINARY)
OLD_BODY_SHA="bfcd6062ea37b8872106884dc723036ad4252ba0b0d62be89cdbb443a3ce282e"
PROFILES=("dev-stock-000",)
PINS_LF={
 APP:"0fed85a0e1d82748bb8942bf7126b2429e21b0ffd333c0d12b97a4acadaa872d",
 "src/window_presentation.rs":"0b8c75f9130d766ceeba913d81f289e0103e34dccb9d339f305753c1516f99af",
 F:"c143623e7f9adb4b98d36e588478326959646f891f696a1c39195cd26efe3214",
 "src/ecs/structures.rs":"bfb3e3a27a14afeebf6bf7a104ab7bed8ec980c4aba2de84e230ea8829fde985",
 "src/ecs/table.rs":"8e3735f81f1be6f5b5ed34fdcf1c1fbd0fcf8ca087f43741c879e0755aa6ec2c",
 "src/ecs/world.rs":"d0678c2b5a3fe78242ca66da0a0f47a855a00d19b3a8da92cf072d9fb59591d8",
 "src/ecs/components/combat.rs":"c284ce9a03e1f680117f9afceebf127a954a0ec2840b0506b0f4157727b046d2",
 "src/play_scene.rs":"6b726648765eeb91ae74604b7942f10cf94e3a0822ec2baf476e80d5df34730d"}
SYSTEM_PATH="docs/architecture/systems.toml"
DATA_PATH="docs/architecture/data.toml"
MASK_PATH="docs/architecture/world-masks.tsv"
CAPTURE_GUARD="ordinary Authority wall overlay; retained camera and current UI/world; live rows in slot order up to and including first overlap"
LIMITS=("bound to :920:52, not :1146:43","no radius fallback proof/mask","no earlier boss/health credit","no Guest/QA","no placement/spawn","no general P4 rights","no runtime occurrence")
APP_ANCHORS={
 771:"let mut world_cam = scene.camera(cam_pos, cam_zoom, vec2(screen_w, screen_h), follow_boss);",
 772:"cam_pos = world_cam.target;",
 859:"let local_draw = if let PlayScene::Guest(view) = &mut scene {",
 862:"} else { Default::default() };",
 863:"world_cam.target = local_draw.camera_target(follow_boss, world_cam.target);",
 864:"cam_pos = world_cam.target;",
 865:"set_camera(&world_cam);",
 866:"let frame = scene.render_frame().with_local_draw(local_draw);",
 878:"render::renderer::render_world_with_walks(",
 883:"if placement_mode != PlacementMode::None && let PlayScene::Authority(world, _) = &scene {",
 885:"let (mx, my) = mouse_position();",
 886:"let world_cursor = world_cam.screen_to_world(Vec2::new(mx, my));",
 918:"PlacementMode::Wall => {",
 919:"let clamped = snap_to_build_grid(world_cursor);",
 920:"let can_place = can_place_wall(world, clamped);",
 940:"set_default_camera();",
 1146:"if can_place_wall(world, clamped_click) {",
}
HELPER_ANCHORS={
 327:"pub fn can_place_wall(world: &World, requested: Vec2) -> bool {",
 330:"if !crate::core::is_map_position(requested) {",333:"let requested = snap_to_build_grid(requested);",
 335:"if distance_sq_to_wall_aabb(world.bosses.boss_pos[0], requested) < 18.0 * 18.0 {",
 339:"let structures = &world.structures;",
 340:"!structures.health.iter().enumerate().any(|(slot, health)| {",
 341:"if !health.is_alive() {",342:"return false;",
 344:"let pos = structures.pos[slot];",345:"let kind = structures.structure_type[slot];",
 348:"if kind == STRUCTURE_WALL {",350:"} else if kind == STRUCTURE_OBELISK {",
 355:"} else if is_altar_structure_type(kind) {",358:"} else {",
 359:"let radius = structures.radius[slot];",360:"distance_sq_to_wall_aabb(pos, requested) < radius * radius"}
DATA_FIELDS=("id","owner_key_lifetime","classification","typed_layout_basis","typed_layout_order")
ROUTES=("P4.authority_ready_no_attempt_paint","P4.authority_ready_successful_attempt_and_paint")
EDGES=("P4.F2.captions -> P4.F2.build_preview","P4.F2.build_preview -> P4.F2.hud")
HEADER="target file body line column expanded mode place call phase dataset read_role source_epoch value_type order caller guard source_line_sha256".split()

def need(ok,message):
 if not ok:
  raise ValueError(message)
def digest(raw):
 return sha256(raw).hexdigest()
def key(s):
 return tuple(getattr(s,k) for k in "target file body line column expanded mode place call".split())
def only(records,field,value):
 rows=[r for r in records if r.get(field)==value]
 need(len(rows)==1,f"missing/duplicate {field}: {value}")
 return rows[0]
def text_lf(raw):
 clean=raw.replace(b"\r\n",b"\n")
 need(b"\r" not in clean, "unrecognized source EOL")
 return clean
def source_check(blobs):
 need(set(blobs)==set(PINS_LF),"Wall2 exact Rust input set")
 logical={n:text_lf(b) for n,b in blobs.items()}
 need({n:digest(b) for n,b in logical.items()}==PINS_LF,"Wall2 source identity drift")
 lines={n:b.decode("utf-8").splitlines() for n,b in logical.items()}
 points={APP:APP_ANCHORS,F:HELPER_ANCHORS,
  "src/ecs/structures.rs":{6:"StructureTable, StructureEntity, StructureRef, StructureMut, StructureIterMut {",9:"pos: Vec2,",12:"structure_type: u8,",21:"health: Health,"},
  "src/ecs/world.rs":{117:"pub struct StructureEntity {",119:"pub pos: Vec2,",124:"pub structure_type: u8,",446:"pub structures: super::structures::StructureTable,"},
  "src/window_presentation.rs":{
 69:"#[derive(Clone, Copy, Default)]",
 70:"pub(crate) struct LocalDrawPose(pub(crate) Option<Vec2>);",
 73:"pub(crate) fn at(self, slot: usize, sampled: Vec2) -> Vec2 {",
 74:"if slot == 0 { self.0.unwrap_or(sampled) } else { sampled }",
 77:"pub(crate) fn camera_target(self, follow: bool, target: Vec2) -> Vec2 {",
 78:"if follow { self.at(0, target) } else { target }",
 91:"pub(crate) fn with_local_draw(mut self, draw: LocalDrawPose) -> Self {",
 92:"self.local_draw = draw;",
 93:"self",
},
  "src/play_scene.rs":{15:"Authority(World, PresentationState),",16:"Guest(ClientProjection),"},
  "src/ecs/table.rs":{6:"pub struct Column<T>(pub(super) Vec<T>);",11:"fn deref(&self) -> &[T] {"},
  "src/ecs/components/combat.rs":{32:"self.current > 0.0"}}
 for n,anchors in points.items():
  for i,expected in anchors.items():
   need(lines[n][i-1].strip()==expected,f"unexpected textual route {n}:{i}")
 return lines
def registry_semantics(systems,data,mask_bytes):
 phase=only(systems["systems"],"id",PHASE)
 rev=only(systems["dataset_system_join"],"dataset",DATASET)
 owner=only(systems["authority_resources"],"id","st")
 ds=only(data["datasets"],"id",DATASET)
 need(phase["checkpoint"]=="P4" and phase["source_refs"]==[f"{APP}:{i}" for i in (883,884,891,920,940)],"owner phase / source route changed")
 need(phase["reads"]==["view.camera_state","view.frame_ui",ROLE,"view.assets"] and phase["writes"]==["device.draw_commands"] and phase["source_epoch"]==EPOCH,"wrong preview epoch or rights")
 need(phase["resources"]==["kernel.arena.preview",DATASET] and rev["systems"].count(PHASE)==1,
      "missing/duplicate reciprocal structure owner")
 need(owner["owner"]=="StructureTable" and owner["dataset"]==DATASET and owner["source"]=="src/ecs/world.rs" and owner["line"]==117,
      "wrong StructureTable owner")
 need(ds["classification"]=="authoritative" and ds["owner_key_lifetime"].startswith("World.structures ID,") and ds["typed_layout_order"].startswith("stable packed order,"),
      "wrong dataset or reordered slot lifecycle")
 route_evidence={}
 for name in ROUTES:
  r=only(systems["route_examples"],"id",name); seq=r["nodes"]
  i=seq.index(PHASE) if seq.count(PHASE)==1 else 0
  need(i>0 and seq[i-1:i+2]==["P4.F2.captions",PHASE,"P4.F2.hud"] and all(r["order_edges"].count(e)==1 for e in EDGES), "preview ordering changed "+name)
  route_evidence[name]={"neighbors":seq[i-1:i+2],"edges":list(EDGES),"guard":r["guard"]}
 rd=csv.DictReader(StringIO(mask_bytes.decode("utf-8"),newline=""),delimiter="\t")
 need(rd.fieldnames==["phase","resource","mask","dataset","direction","status","source","positions","unbound_fields"],"mask report schema changed")
 mask_matches=[r for r in rd if r["phase"]==PHASE]
 need(not mask_matches,"scope drift: phase acquired a mask; do not absorb it as blanket rights")
 return {"phase":phase,"reciprocal":{"dataset":DATASET,"system":PHASE},"owner":owner,
         "dataset":{f:ds[f] for f in DATA_FIELDS},"ordinary_routes":route_evidence,"new_mask_rows":[]}

def loaded_registry(root):
 return tomllib.loads((root/SYSTEM_PATH).read_text(encoding="utf-8")),tomllib.loads((root/DATA_PATH).read_text(encoding="utf-8")),(root/MASK_PATH).read_bytes()
def require_binding(s,pairs,tags):
 need(key(s) in TERMINALS and pairs=={(PHASE,DATASET)} and set(tags)==TAGS,"non-exact Wall2 attach")
def resolve(*,sites,pending,linked,used,blobs,systems,data,mask_bytes,declared_route=(PHASE,DATASET,"read",CAPTURE_GUARD)):
 need(declared_route==(PHASE,DATASET,"read",CAPTURE_GUARD),"wrong phase, direction, or guard")
 lines=source_check(blobs)
 registry_semantics(systems,data,mask_bytes)
 selected={}
 caller=None
 for s in sites:
  k=key(s)
  if k[:3]==TERM_KEY:
   need(k in ALL_LEAVES and k not in selected,"unknown/duplicate Wall2 closure leaf")
   selected[k]=s
  if k[:5]==CALL_KEY[:5]:
   need(k==CALL_KEY and caller is None,"foreign/colliding Wall2 typed call")
   caller=s
 need(set(selected)==ALL_LEAVES and caller is not None and set(sites[caller])==TAGS,"missing exact body/caller")
 need(set(sites.get(CLICK_KEY, ()))==TAGS, "missing distinct Wall2 click control")
 # Carrying &World at the APP call is evidence of the path, not an additional terminal.
 need(not linked.get(caller) and caller not in used,"stale overlapping carrier context")
 for s in selected.values():
  need(set(sites[s])==TAGS and pending.get(s)=="effect-no-phase" and not linked.get(s) and s not in used,"stale/untyped Wall2 leaf")
 out=StringIO(newline="")
 w=csv.writer(out,delimiter="\t",lineterminator="\n")
 w.writerow(HEADER); bindings={}
 for i,((line,col,place,typ,_),k) in enumerate(zip(TERMS,TERMINALS),1):
  s=selected[k]; owners={(PHASE,DATASET)}; require_binding(s,owners,sites[s])
  bindings[s]=owners
  w.writerow((*k[:5],str(k[5]),*k[6:],PHASE,DATASET,ROLE,EPOCH,typ,i,"src/main.rs:920:52",CAPTURE_GUARD,digest(lines[F][line-1].encode("utf-8"))))
 need(set(key(s) for s in bindings)==set(TERMINALS) and selected[RADIUS] not in bindings,"radius or nonterminal credit")
 return out.getvalue(),bindings
