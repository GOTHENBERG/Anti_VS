"""Closed static ProjectileTable column effects in two ordered slot loops.

Use after original HIR, registry/owner, mask, supplement, and catalogue checks.
*Never* imply that a conditional branch ran. No alias binding, bounds check,
membership, expiry, earlier witness, health operation or macro expansion is
promoted. In particular :856 is NOT a P1 pr@after_move read.
"""
from hashlib import sha256
from collect_world import SIM, require
from phase_masks import directions, resource_for

NAME = "projectile-value.tsv"
M, C, P = "P1.move.projectile", "P1.combat.projectiles", "P7.combat.boss_projectiles"
DS = "kernel.projectiles"
BUDGET = "authority.proj.contact_budget"
PREFIX = "src/ecs/systems/"
MOV, COM, COOP, TICK = (PREFIX + s + ".rs" for s in ("movement","combat","coop","tick"))
SCHEMA, MACRO, WORLD = ("src/ecs/" + f + ".rs" for f in ("projectiles","table","world"))
MOVE = "ecs::systems::movement::update_movement_with_presentation"
BOSS = "ecs::systems::combat::resolve_projectile_contacts"
BEFORE = "ecs::systems::combat::update_combat_with_presentation"
INNER = "ecs::systems::coop::update_post_effects_tick_inner"
ALIVE = "ecs::systems::coop::update_all_boss_combat_with_presentation"
EXPIRE = "ecs::systems::combat::expire_projectiles"
TABLE = "ecs::projectiles::ProjectileTable::"
# LF source pins: no path broadening, row remap, alias reassignment, extra
# call, slot shadow, expiry movement, or widened guards under the same proof.
PINS = {
    MOV:"81e3dbe7fdfb69b4b812decb615ef38bd57dfd0e5974f934ee2357a636469a38",
    COM:"549515559c51a57720fb3bb27af710e4d66c032fc93c310a867a02dd91bbd6cb",
    COOP:"f0aa43b4005eeb19030df6f39bef357c20719099f4164b893f75ad5503e3d7d7",
    TICK:"3990af3b2151fa1078c8a872669ceb4087e86a06420b975e256ec6aa0dfd2618",
    SCHEMA:"530c750c2b5ebb2006c20623fcb565663406b1fa5c4b1ab6dca36c98d04d9cae",
    MACRO:"8e3735f81f1be6f5b5ed34fdcf1c1fbd0fcf8ca087f43741c879e0755aa6ec2c",
    WORLD:"d0678c2b5a3fe78242ca66da0a0f47a855a00d19b3a8da92cf072d9fb59591d8",
}
# Tuple = line, column, field. Explicit subset; never derive these from the
# changing queue alone. The two slot aliases have different binding names.
VM = [(230,24,"lifetime"), (231,31,"pierce"), (234,19,"pos"),
      (235,23,"faction"), (236,31,"homing_strength"), (237,23,"vel"),
      (310,24,"owner_boss_id"), (317,28,"source_weapon"), (360,9,"pos"), (361,9,"vel")]
VC = [(828,27,"faction"), (834,28,"prev_pos"), (835,26,"pos"), (836,29,"radius"),
      (851,35,"damage_type"), (852,41,"armor_penetration"), (856,24,"pierce"),
      (960,48,"vel"), (1017,27,"pos"), (1018,50,"prev_pos"), (1019,54,"radius"),
      (1041,34,"id"), (1042,29,"damage"), (1043,29,"damage_type"), (1044,29,"armor_penetration")]
BOSSPACKET = "ecs::components::combat::DamagePacket::boss"
CALLEE = {960:"glam::Vec2::normalize_or_zero", 1018:"ecs::systems::combat::ProjectileSweep::new",
          1041:"std::prelude::v1::Some", 1042:BOSSPACKET,1043:BOSSPACKET,1044:BOSSPACKET}
GUARDS = {
    230:"slot", 231:"lifetime>0-or-NaN", 828:"live", 834:"live/boss",835:"live/boss",
    836:"live/boss",851:"live/boss/contact",852:"live/boss/contact",
    856:"live/boss/each-contact/post-decrement",960:"live/boss/mob/knockback-enabled",
    1017:"live/director",1018:"live/director",1019:"live/director",
    **{n:"live/director/hit/not-parried/not-invulnerable" for n in range(1041,1045)}}
HEAD = "source line column body mode place call phase dataset column_type alias_line guard mask edition route"
def load_sources(root):
    src={}
    for path, digest in PINS.items():
        f=(root/path).resolve()
        require(f.is_relative_to((root/"src").resolve()), f"bad path {path}")
        text=f.read_text(encoding="utf-8")
        require(sha256(text.encode()).hexdigest()==digest, f"unreviewed projectile source {path}")
        src[path]=text.splitlines()
    return src

def resolve(sites, phases, resources, owners, data, registry, rules, src, pending, linked, records, effects, tags):
    # Registry must have passed read_registry() + check_registry() and the
    # supplement verifier. Recheck joins explicitly for standalone consumers.
    require(len(tags)==64 and all(t.isupper() for t in tags), "missing ordinary profiles")
    for file,pin in PINS.items():
        require(sha256(("\n".join(src[file])+"\n").encode()).hexdigest()==pin,
                f"changed alias, branch, or schema {file}")
    all_tags=tags | {t.lower() for t in tags}
    loc={}
    for s in sites:
        if s.target==SIM and s.file in (MOV,COM,COOP,TICK):
            loc.setdefault((s.file,s.line,s.column),[]).append(s)
    def exact(path,n,col,body,mode,place,call=""):
        matches=loc.get((path,n,col),[])
        require(len(matches)==1,f"ambiguous HIR {path}:{n}:{col}")
        s=matches[0]
        require(not s.expanded and (s.body,s.mode,s.place,s.call)==(body,mode,place,call)
                and sites[s]==all_tags,f"wrong target/body/mode/alias/callee/cfg {s}")
        return s
    def literal(path,n,text):
        require(src[path][n-1].strip()==text,f"source drift {path}:{n}")
    def anchor(phase,path,n):
        require(phases[phase]["source_refs"].count(f"{path}:{n}")==1, f"unregistered anchor {phase}:{n}")
    # Exact *typed* ingress, environment interposition and retirement order.
    exact(TICK,154,56,"ecs::systems::tick::advance_tick","borrow-mut","*",INNER)
    exact(COOP,422,84,INNER,"borrow-mut","*",MOVE)
    exact(COOP,423,34,INNER,"borrow-mut","*","ecs::systems::coop::update_coop_boss_environment")
    exact(COOP,428,60,INNER,"borrow-mut","*",ALIVE)
    exact(COOP,374,8,ALIVE,"borrow","*","ecs::world::World::any_boss_alive")
    exact(COOP,375,84,ALIVE,"borrow-mut","*",BEFORE)
    exact(COM,427,47,BEFORE,"borrow-mut","*",BOSS)
    exact(COM,431,24,BEFORE,"borrow-mut","*",EXPIRE)
    exact(COM,1198,5,EXPIRE,"borrow-mut","~projectiles", TABLE+"retain_by")
    for n in (374,375,428): anchor("P1.combat.route",COOP,n)
    for phase,file,n in [("P1.move.route",COOP,422),("P1.combat.expire",COM,431),
                         (M,MOV,359),(C,COM,427),(C,COM,815),(P,COM,855),(P,COM,857)]:
        anchor(phase,file,n)
    literal(COOP,374,"if world.any_boss_alive() {")
    literal(MOV,228,"let shots = &mut world.projectiles;")
    literal(COM,815,"let projectiles = &mut world.projectiles;")
    literal(MOV,229,"for slot in 0..shots.len() {")
    literal(COM,822,"for slot in 0..projectiles.len() {")
    literal(MOV,359,"shots.prev_pos[slot] = pos;")
    literal(MOV,360,"shots.pos[slot] = pos + vel * dt.min(lifetime);")
    literal(MOV,361,"shots.vel[slot] = vel;")
    for path,n,col,b in [(MOV,228,28,MOVE),(COM,815,38,BOSS)]:
        exact(path,n,col,b,"borrow-mut","projectiles")
    exact(MOV,229,20,MOVE,"borrow","~projectiles",TABLE+"len")
    exact(COM,822,24,BOSS,"borrow","~projectiles",TABLE+"len")
    prev=exact(MOV,359,9,MOVE,"write","~projectiles.prev_pos[]")
    require(prev not in pending and linked.get(prev)==[M],"prev_pos already witnessed; no repeat")
    # Guarded registry epoch checks. P7 is supplementary and is never
    # substituted for after_move or the simultaneous P1 logical operation.
    ed=registry["editions"]
    require(ed["now"]=="current same tick, honoring earlier writer order" and
            ed["after_move"]=="current post-movement columns; co-op environment updates later before MovementDone",
            "unknown projectile epoch")
    phase_kinds={M:"stock_and_diagnostic", C:"living_combat",
                 P:"ordinary authority shared sim crate, no external/codec branch"}
    joins=[r for r in registry["dataset_system_join"] if r["dataset"]==DS]
    require(len(joins)==1 and owners["projectiles"]==resources["pr"]["dataset"]==DS and
            resources["pr"]["owner"]=="ProjectileTable","projectile owner")
    for ph,cfg in phase_kinds.items():
        require(phases[ph]["cfg"]==cfg and phases[ph]["resources"].count(DS)==1 and
                joins[0]["systems"].count(ph)==1, f"owner/cfg drift {ph}")
    for ph,r,w in [(M,"pr@now","pr@after_move"),(C,"pr@after_move","pr@after_combat")]:
        for lane,expected in [("reads",r),("writes",w)]:
            masks=phases[ph][lane]+rules["phase"][ph].get(lane,[])
            require([m for m in masks if m.partition("@")[0]=="pr"]==[expected],f"wrong {ph} {lane}")
    require(rules["phase"][M]["within"]==MOV+":359" and rules["phase"][C]["at"]==COM+":427",
            "detached stage")
    rows=[r for r in data["physical_storage"] if r["storage_type"]=="ProjectileTable"]
    require(len(rows)==1 and rows[0]["current_family"]==DS and rows[0]["owner_authority"]==WORLD+":442",
            "missing authority table")
    literal(WORLD,442,"pub projectiles: super::projectiles::ProjectileTable,")
    columns=[token.split(":",1) for token in ("".join(x.split()) for x in rows[0]["column_root_types"])]
    require(rows[0]["physical_columns"]==len(columns)==len(dict(columns))==14 and
            [":".join(p)+"," for p in columns]==["".join(l.split()) for l in src[SCHEMA][8:22]],
            "physical column schema drift")
    # Every write in the reviewed slot loop is enumerated. Mutating lifetime
    # and pierce on the Director branch does NOT overwrite id, damage, type,
    # or penetration. Boss pierce is different: :855 is an immediately
    # preceding RMW, not the ingress pierce (:823).
    literal(COM,854,"for contact in projectile_contacts.iter() {")
    literal(COM,855,"projectiles.pierce[slot] -= 1;")
    literal(COM,856,"if projectiles.pierce[slot] > 0 {")
    rmw=exact(COM,855,21,BOSS,"rmw","~projectiles.pierce[]")
    exact(COM,857,25,BOSS,"write","~projectiles.homing_strength[]")
    exact(COM,1032,21,BOSS,"write","~projectiles.lifetime[]")
    exact(COM,1033,21,BOSS,"write","~projectiles.pierce[]")
    prior=[e for e in effects if (e["scope"],e["source"],e["line"])==(P,COM,"855")]
    require(len(prior)==1 and prior[0]["column"]=="21" and prior[0]["mode"]=="rmw"
            and prior[0]["place"]==rmw.place and prior[0]["dataset"]==DS and
            prior[0]["reads"]==prior[0]["writes"]==BUDGET and prior[0]["previous_status"]=="missing-R"
            and prior[0]["via"]==COM+":806" and rmw not in pending
            and rules["phase"][P]=={"within":COM+":806","reads":[BUDGET]}
            and phases[P]["writes"].count(BUDGET)==1 and BUDGET not in phases[P]["reads"],
            "no exact, reviewed P7 post-decrement access")
    lines=["\t".join(HEAD.split())]
    proved={}
    for path,body,scope,alias,bind,targets in [(MOV,MOVE,M,"shots",228,VM),(COM,BOSS,C,"projectiles",815,VC)]:
        incoming={s for s in pending if s.target==SIM and s.body==body and s.file==path
                  and s.place.startswith("~projectiles.") and s.mode in ("read","rmw","write")}
        used=set()
        for n,col,field in targets:
            mode="write" if path==MOV and n in (360,361) else "read"
            site=exact(path,n,col,body,mode,"~projectiles."+field+"[]",CALLEE.get(n,""))
            require(site in incoming and pending[site]=="mask-only" and site not in linked and
                    resource_for(site)=="pr" and site not in used, f"not an open terminal {site}")
            key=(scope,"pr","pr",DS,directions(site),"present",path)
            require(records.get(key,[]).count(site)==1, f"stale candidate {site}")
            expr=f"{alias}.{field}[slot]"
            require(src[path][n-1][col-1:].startswith(expr), f"wrong slot/alias {n}")
            phase=scope
            if scope==M:
                epoch="now" if mode=="read" else "after_move"
                mask="pr@"+epoch
                route="tick:154>coop:422>movement:228-362"
            else:
                epoch,mask="after_move","pr@after_move"
                route="tick:154>coop:428>coop:374-375>combat:427>combat:815"
                if n==856:
                    phase,epoch,mask=P,"post-:855/current-contact",BUDGET
                    route+=">combat:854-855"
            witness=(path,n,col,body,site.mode,site.place,site.call or "-",phase,DS,
                     dict(columns)[field],bind,GUARDS.get(n,"live"),mask,epoch,route)
            lines.append("\t".join(map(str,witness)))
            used.add(site)
            proved[site]=(phase,DS)
        require(used==incoming, f"unreviewed projectile terminal {incoming ^ used}")
    return "\n".join(lines)+"\n",proved

