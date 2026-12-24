"""S01.3: three exact dropped-gem ID ledger uses before append.

Only the living Combat route is credited. Both source and typed bodies are
pinned. The already verified structural and helper reports are prerequisites,
not additional credit. The public QA-only entry remains uncredited here.
"""
import csv
import io
from hashlib import sha256
import tomllib
from check_world import Site
from collect_world import APP, SIM, require

NAME = "drop-identity.tsv"
WORLD="src/ecs/world.rs"
TICK="src/ecs/systems/tick.rs"
COOP="src/ecs/systems/coop.rs"
COMBAT="src/ecs/systems/combat.rs"
QA="src/qa/lab.rs"
TABLE="src/ecs/table.rs"
GEMS="src/ecs/gems.rs"
P1="P1.combat.xp"
P7="P7.combat.gem_xp"
IDENT="kernel.world.identity-and-contributors"
GEM="kernel.gems"
NEAR="sim.combat.scratch.nearby"
DROPS="sim.combat.scratch.dropped_gems"
W="ecs::world::World::"
ASSIGN=W+"assign_drop_ids"
APPEND=W+"append_dropped_gems"
ONE=W+"insert_dropped_gem"
CO="ecs::systems::coop::"
CM="ecs::systems::combat::"
XP=CM+"distribute_gem_xp_and_level_ups"
HASH="std::collections::HashSet::<T, S, A>::"
SLICE="core::slice::<impl [T]>::"
GT="ecs::gems::GemTable::"
TAGS={f"{p}{i:02}" for i in range(64) for p in "Nn"}
QATAGS={f"{p}{i:02}" for i in range(64) if i%32>=24 for p in "Nn"}
PINS={
WORLD:"d0678c2b5a3fe78242ca66da0a0f47a855a00d19b3a8da92cf072d9fb59591d8",
GEMS:"604f554bca3128a7fd6c30be3fa24aa081ea6ddb74b4ae7cee8c8f059e8ee336",
TABLE:"8e3735f81f1be6f5b5ed34fdcf1c1fbd0fcf8ca087f43741c879e0755aa6ec2c",
COMBAT:"549515559c51a57720fb3bb27af710e4d66c032fc93c310a867a02dd91bbd6cb",
COOP:"f0aa43b4005eeb19030df6f39bef357c20719099f4164b893f75ad5503e3d7d7",
TICK:"3990af3b2151fa1078c8a872669ceb4087e86a06420b975e256ec6aa0dfd2618",
QA:"3217818639d798943af7ff80e6aba5fb3a45c6388c306687b293a2e0aed5d6a5",
"world-helpers.tsv":"08e5cd9db6d0c8280dddc79d8fea84d364c4e00fc0c0acf330c58e8cd43f2c8f",
"world-structural.tsv":"b1ce1f067bb79806f9b5cd927c53ad48b60cb28573003005de237ab430ba7ac5",
"world-effects.toml":"bac9519131d5dcb68968596dc1c3277a7fd26a546b8a39bfa4b9ee7256b64d5f",
"data.toml":"accbbee3f2883786d13977be7c514ea2b1043a36b0bcab04356a7f57dfc1a16b",
"systems.toml":"c1e12f559a218ebec047ff1a3b536c35cb6447d4b003ed1a66383b72c0a30068",
}

def digest(raw):
    return sha256(raw.encode("utf8") if isinstance(raw,str) else raw).hexdigest()

def rows(raw):
    return list(csv.DictReader(io.StringIO(raw),delimiter="\t"))

def ordinary(tags):
    return any(t.isupper() for t in tags)

def anchors(src):
    def at(file,line,token):
        require(token in src[file].splitlines()[line-1],f"{file}:{line} lost {token}")
    for loc,token in (
        (109,"struct SoulGemEntity"),(110,"pub id: usize,"),
        (443,"gems: super::gems::GemTable,"),(444,"used_gem_ids: HashSet<usize>,"),
        (445,"next_reward_gem_id: usize,"),(701,"used_gem_ids: HashSet::new()"),
        (702,"next_reward_gem_id: usize::MAX,"),(708,"next_entity_id: 1,"),
        (727,"self.assign_drop_ids(std::slice::from_mut(&mut gem), None);"),
        (728,"self.gems.push(gem);"),(736,"if drops.is_empty() {"),(737,"return;"),
        (739,"self.assign_drop_ids(drops, Some(external_ids));"),
        (740,"external_ids.clear();"),(741,"self.gems.append(drops);"),
        (747,"let live = &self.gems.id[..];"),(748,"let issued = &mut self.used_gem_ids;"),
        (749,"issued.reserve(drops.len());"),(753,"let external = external_ids"),
        (754,".filter(|_| drops.len() >= 128 && live.len() >= 64)"),
        (755,".map(|index| {"),(756,"index.clear();"),
        (757,"index.extend(live.iter().copied().filter(|id| !issued.contains(id)));"),
        (758,"index.sort_unstable();"),(759,"index.as_slice()"),
        (761,"let mut claim = |id| {"),
        (762,"external.map_or_else(|| live.contains(&id), |index| index.binary_search(&id).is_ok())"),
        (763,"!occupied && issued.insert(id)"),(765,"for gem in drops {"),
        (766,"if !claim(gem.id) {"),(767,"while !claim(self.next_reward_gem_id) {"),
        (768,"self.next_reward_gem_id -= 1;"),(770,"gem.id = self.next_reward_gem_id;"),
        (771,"self.next_reward_gem_id -= 1;"),(777,"let id = self.next_entity_id;"),
        (778,"self.next_entity_id += 1;")):
        at(WORLD,loc,token)
    for f,line,token in (
        (GEMS,7,"id: usize,"),(TABLE,12,"&self.0"),(TABLE,33,"pub $first: $crate::ecs::table::Column<$first_ty>"),
        (TABLE,131,"self.$first.0.push(entity.$first);"),(COOP,374,"if world.any_boss_alive() {"),
        (COOP,428,"update_all_boss_combat_with_presentation(presentation, world, dt);"),
        (COMBAT,437,"distribute_gem_xp_and_level_ups(presentation, world, &mut scratch);"),
        (COMBAT,1482,"world.append_dropped_gems(&mut scratch.dropped_gems, &mut scratch.nearby);"),
        (COMBAT,1484,"if world.gems.len() > 350"),(QA,807,"let id = w.alloc_id();"),
        (QA,808,"w.insert_dropped_gem(SoulGemEntity"),(QA,809,"id,")):
        at(f,line,token)
    for f in (WORLD,GEMS,TABLE,COOP,COMBAT,TICK,QA):
        require(digest(src[f])==PINS[f],"unreviewed source, alias or order: "+f)

def check_owner(sys,data,rules,src):
    p={v["id"]:v for v in sys['systems']}
    r={v['id']:v for v in sys['authority_resources']}
    owners={v["dataset"]:v["systems"] for v in sys['dataset_system_join']}
    datasets={x['id']:x for x in data['datasets']}
    need=((P1,GEM,'g@after_move','g@after_combat'),
          (P1,IDENT,'id@after_combat','id@after_combat'),
          (P7,IDENT,'authority.identity','authority.identity'),
          (P7,NEAR,'combat.nearby','combat.nearby'),
          (P7,DROPS,'combat.gem_drops','combat.gem_drops'))
    for phase,ds,read,write in need:
        s=p[phase]
        require(ds in datasets and ds in s['resources'] and phase in owners[ds],"one-sided owner "+ds)
        require(read in (s['reads']+rules['delegate'].get(phase,{}).get("reads",[]))
                and write in s['writes'],"missing mask "+read+"/"+write)
    require(r["g"]["dataset"]==GEM and r["g"]["owner"]=="GemTable" and
            "id:usize" in r["g"]["type"] and r["id"]["dataset"]==IDENT and
            r["id"]["owner"]=="World" and "reward_ledgers" in r["id"]["type"],
            "wrong counter or physical owner")
    require('used_gem_ids HashSet<usize>' in datasets[IDENT]['typed_layout_basis'] and
            'next_reward_gem_id usize' in datasets[IDENT]['typed_layout_basis'] and
            any(a['file']==WORLD and {444,748}.issubset(a['lines']) for a in
                datasets[IDENT]['first_party_source_anchors']),"identity anchors")
    # The id locator names next_entity_id, not the reward ledger. Keep its own anchors above.
    st,=[x for x in data['physical_storage'] if x['id']=='storage.GemTable']
    require(st["current_family"]==GEM and st["column_root_types"][0]=="id: usize"
            and WORLD+":747" in st["reader_anchors"] and st["owner_authority"]==WORLD+":443",
            "GemTable identity layout")
    require(p[P1]['cfg']=='living_combat' and rules['phase'][P1]['at']==COMBAT+':437' and
            COMBAT+':437' in p[P1]['source_refs'] and
            rules["delegate"][P1]['reward']==[COMBAT+':1482',WORLD+':739'] and
            sys["editions"]["after_move"].startswith("current post-movement") and
            sys["editions"]["after_combat"].startswith("same Combat barrier"),"wrong call epoch")
    require({COMBAT+':437',COMBAT+':1482',*(WORLD+':'+str(i) for i in
             (736,739,740,741,746,747,748,754,756,757,758,759,762,763,765,766,770))}
            <=set(p[P7]['source_refs']),"lost gem_xp refs")
    for f in ('systems.toml','data.toml','world-effects.toml'):
        require(digest(src[f])==PINS[f],"registry pin "+f)

def typed(sites):
    # Pin full compiler identity, not just location. Optional closures must
    # remain distinct; scope does not imply unconditional runtime execution.
    found={}
    def check(file,n,c,body,mode='borrow-mut',place='*',call=''):
        s=Site(APP if file==QA else SIM,file,body,n,c,False,mode,place,call)
        require(sites.get(s)==(QATAGS if file==QA else TAGS),f"typed call/tag drift at {s}")
        found[file,n,c]=s
        return s
    check(TICK,154,56,'ecs::systems::tick::advance_tick',call=CO+'update_post_effects_tick_inner')
    check(COOP,428,60,CO+'update_post_effects_tick_inner',call=CO+'update_all_boss_combat_with_presentation')
    check(COOP,375,84,CO+'update_all_boss_combat_with_presentation',call=CM+'update_combat_with_presentation')
    check(COMBAT,437,51,CM+'update_combat_with_presentation',call=XP)
    check(COMBAT,1482,5,XP,call=APPEND)
    check(QA,807,26,'qa::lab::Lab::run',call=SIM+'::'+W+'alloc_id')
    check(QA,808,17,'qa::lab::Lab::run',call=SIM+'::'+ONE)
    check(WORLD,727,9,ONE,call=ASSIGN)
    check(WORLD,728,14,ONE,place="gems",call=GT+'push')
    check(WORLD,739,9,APPEND,call=ASSIGN)
    check(WORLD,741,14,APPEND,place="gems",call=GT+'append')
    def clo(*ids):
        return ASSIGN+''.join('::{closure#'+str(n)+'}' for n in ids)
    check(WORLD,747,26,ASSIGN,'borrow','gems.id[]')
    check(WORLD,748,32,ASSIGN,'borrow-mut','used_gem_ids')
    check(WORLD,749,9,ASSIGN,'borrow-mut','~used_gem_ids',HASH+'reserve')
    check(WORLD,754,47,clo(0),'borrow','~gems.id[]',SLICE+'len')
    check(WORLD,757,30,clo(1),'borrow','~gems.id[]',SLICE+'iter')
    check(WORLD,757,64,clo(1,0),'borrow','~used_gem_ids',HASH+'contains')
    check(WORLD,762,52,clo(2,0),'borrow','~gems.id[]',SLICE+'contains')
    check(WORLD,763,26,clo(2),'borrow-mut','~used_gem_ids',HASH+'insert')
    for n,c,mode in ((767,35,'read'),(768,26,'rmw'),(770,31,'read'),(771,22,'rmw')):
        check(WORLD,n,c,ASSIGN,mode,'next_reward_gem_id','<indirect>' if n==767 else '')
    scoped={s for s,t in sites.items() if ordinary(t) and s.target==SIM and s.file==WORLD
            and (s.body in (ONE,APPEND,ASSIGN) or s.body.startswith(ASSIGN+'::'))
            and not s.mode.startswith('param-')}
    require(scoped=={s for s in found.values() if s.file==WORLD},"unexpected drop body or closure")
    callees={ONE,APPEND,ASSIGN,XP}
    def leads(s):
        return s.call.removeprefix(SIM+"::") in callees
    require({s for s,t in sites.items() if ordinary(t) and leads(s)}
            =={s for s in found.values() if leads(s)},"unknown ordinary entry; caller review required")
    return found

def assess(sites,pending,src):
    anchors(src)
    check_owner(*(tomllib.loads(src[f]) for f in ('systems.toml','data.toml','world-effects.toml')),src)
    found=typed(sites)
    struct=rows(src['world-structural.tsv'])
    helpers=rows(src['world-helpers.tsv'])
    for n,phase in ((728,'public-api-with-qa-caller'),(741,'authority')):
        hit,=[x for x in struct if x['file']==WORLD and int(x['line'])==n]
        require(hit["context"]==phase and hit["storage"]=="storage.GemTable" and
                hit["call"]==found[WORLD,n,14].call,"membership context drift")
    for n,c,mode in ((767,35,'R'),(768,26,'RW'),(770,31,'R'),(771,22,'RW')):
        row,=[x for x in helpers if x['source']==WORLD and int(x['line'])==n and int(x['column'])==c]
        require((row['scope'],row['evidence'],row['dataset'],row['direction'],row['lane'])==
                (P1,'hir',IDENT,mode,'id@after_combat') and row['via_or_lease']==
                f"{COMBAT}:437>{COMBAT}:1482>{WORLD}:739","existing helper drift")
    for x in found.values():
        if x.file==WORLD:
            require((x in pending)==(x.line not in [741,767,768,770,771]),"status drift "+str(x))
    eligible={
        (757,64):(P7,IDENT,"authority.identity","R","Some(index) && drops>=128 && live>=64; per live ID; pre-claim ledger"),
        (762,52):(P1,GEM,"g@after_move","R","no selected index in the batch; per claim; pre-append live ID slice"),
        (763,26):(P7,IDENT,"authority.identity","RW","!occupied after branch lookup; membership write only on successful fresh insert"),
    }
    hold={727:"QA/public None route, not living Combat delegation",728:"public membership outside scope",
          739:"whole receiver; no claim of exhaustive method coverage",747:"borrow of original live slice",
          748:"mutable ledger handle only",749:"capacity only",754:"slice length, not ID value",
          757:"iter capability; payload consumed by copied/filter separately"}
    result={}
    out=io.StringIO()
    w=csv.writer(out,delimiter="\t",lineterminator="\n")
    w.writerow((*Site._fields,'decision','phase','dataset','mask','effect','scope'))
    for (file,n,c),x in sorted(found.items()):
        if file!=WORLD:
            continue
        if (n,c) in eligible:
            phase,ds,mask,direction,note=eligible[n,c]
            require(x in pending,"already credited")
            result[x]=(phase,ds,direction)
            w.writerow((*x,"CANDIDATE",phase,ds,mask,direction,note))
        elif n==741:
            w.writerow((*x,"KNOWN",P7,GEM,"authority.gem.membership","-","existing structural append; no new link"))
        elif n>=767:
            w.writerow((*x,"KNOWN",P1,IDENT,"id@after_combat","R" if x.mode=="read" else "RW","counter, collision branch; credited via world-helpers.tsv"))
        else:
            w.writerow((*x,"HOLD","-","-","-","-",hold[n]))
    require(len(result)==3,"wrong candidate count")
    return result,out.getvalue().encode("utf8")


def approved_inputs(root, out, rules):
    result = {}
    for name, expected in PINS.items():
        if name.startswith("src/"):
            path = root / name
        elif name in ("world-structural.tsv", "world-helpers.tsv"):
            path = out / name
        else:
            path = root / "docs/architecture" / name
        text = path.read_text(encoding="utf-8")
        require(digest(text) == expected, "drop-proof input drift: " + name)
        result[name] = text
    require(tomllib.loads(result["world-effects.toml"]) == rules, "wrong checked drop rules")
    return result
