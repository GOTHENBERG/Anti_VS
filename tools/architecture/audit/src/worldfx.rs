//! Maintained World-FX actual-registry review lane; no scanning or authority issuance.
use crate::{facts, fence::*, graph};
use serde_json::{Value,json};
use std::{collections::{BTreeMap,BTreeSet},path::Path};
use toml_edit::{DocumentMut,Table};

const RELEASE: &str = "anti-vs-world-fx-registry-review-v1";
const CONTEXT: &str = "anti-vs-world-fx-current-projection-v1";
const PHASE: &str = "P4.F2.world_effects";
const ROSTER: &str = "kernel.boss.roster";
const INVENTORY: &str = "kernel.boss.inventory";
const LEAF: &str = "src/render/renderer.rs";
const HEADER: &str = "World-FX read-role v1: shared selected RenderFrame.state / MatchView, packed slot 0 (authority primary); no authority write or HUD read is asserted by these roles. Derived draw values are not owners. Conditional branches only; no whole guest/runtime claim.";
const META_SYSTEMS: &str = "metadata/docs/architecture/systems.toml";

fn projection(v:&Value, a:&Value, expected_context:&str, authority_sha:&str) -> Res<()> {
    keys(v,&["kind","candidate_snapshot_sha256","preimage_snapshot_sha256","map_sha256",
        "cargo_lock_sha256","graph_projection_sha256","data_sha256","systems_sha256","authority_sha256"])?;
    pass(v["kind"]==CONTEXT && v["authority_sha256"]==authority_sha, "worldfx-context-kind-or-authority")?;
    for k in ["candidate_snapshot_sha256","preimage_snapshot_sha256","map_sha256","cargo_lock_sha256",
              "graph_projection_sha256","data_sha256","systems_sha256","authority_sha256"] {
        pass(pin(st(&v[k])?),"worldfx-context-sha")?;
    }
    let old=&a["expectation_context"];
    pass(a["current_pre_data"]==v["data_sha256"],"worldfx-stock-data-projection")?;
    pass(pin(st(&a["current_pre_systems"])?),"worldfx-stock-systems-projection")?;
    let manifest=&a["pinned_projected_metadata_and_ordinary_sha256"];
    pass(old["kind"]=="isolated-world-fx-review-expectation-v1"&&a["prefix_source_graph_roles_unchanged"]==true,
         "worldfx-independent-expectation-shape")?;
    pass(manifest[META_DATA]==v["data_sha256"] && manifest[META_GRAPH]==v["graph_projection_sha256"]
        && manifest[META_LOCK]==v["cargo_lock_sha256"] && manifest[META_SYSTEMS]==a["current_pre_systems"],
        "worldfx-mixed-authority-metadata")?;
    for (k,x) in [("candidate_snapshot_sha256",&old["expected_candidate_input_digest_if_only_systems"]),
         ("preimage_snapshot_sha256",&old["expected_live_input_digest"]),("map_sha256",&old["map_sha256"]),
         ("cargo_lock_sha256",&manifest["metadata/Cargo.lock"]),("graph_projection_sha256",&old["active_cfg_graph_sha"]),
         ("data_sha256",&old["data_sha256"]),("systems_sha256",&old["systems_sha256"])] {
        pass(&v[k]==x,"worldfx-mixed-pair-or-review-projection")?;
    }
    let got=hash(&serde_json::to_vec(v).map_err(|_|"worldfx-context-json")?);
    pass(got==expected_context,"worldfx-stale-context")
}

// Input is a fresh AST fact plus the same fenced locator checked by facts::fx;
// the rendered role/qualifier is not an imported prior pass/result.
fn typed_role(f:&Value,s:&Value)->Res<Value> {
    let line=u(&s["line"])?;
    let family=st(&s["family"])?;
    let expr=st(&s["expr"])?;
    let (branch, owner, mask, typed, base_leaf)=match (family,line) {
        ("timer",278)=>("meditation",ROSTER,"timers","boss_still_time:f32:copy".to_owned(),"boss_still_time"),
        ("timer",287)=>("spore",ROSTER,"timers","boss_mushroom_still_time:f32:copy".to_owned(),"boss_mushroom_still_time"),
        ("passive",286)=>("spore",INVENTORY,"passive_level","passives.kind+level:SporeMushroom:u8:copy".to_owned(),"passives.kind+level"),
        ("weapon-ref",384)=>("hammer",INVENTORY,"selected_weapon_bonus",
            "weapons.kind:HolyHammer:Option<&WeaponSlot>:borrow_then_selected_bonus_projectiles:u32_copy".to_owned(),"weapons.kind+bonus_projectiles"),
        ("twin",354|385|415|445|473|509)=>{
            let branch=match line{354=>"blade",385=>"hammer",415=>"light",445=>"aegis",473=>"invincible",_=>"scriptures"};
            (branch,INVENTORY,"twin_prism_draw_count","passives.kind+level:TwinPrism:usize:detached_draw_count".to_owned(),"passives.kind+level")
        },
        ("charges",537|538)=>("astral",INVENTORY,"astral_cloak_charges","astral_cloak_charges:u8:copy".to_owned(),"astral_cloak_charges"),
        ("predicate",313|314|337|353|383|414|444|472|506|507|539)=>{
            let kind=expr.strip_prefix("world.bosses.boss_inventory[0].has_weapon(WeaponType::")
                .and_then(|x|x.strip_suffix(')')).ok_or("worldfx-nonprimary-or-unknown-predicate")?;
            let branch=match kind {
                "FireAura"|"NetherBlaze"=>"fire","BlizzardStorm"=>"blizzard","BladeSquall"=>"blade","HolyHammer"=>"hammer",
                "LightBastion"=>"light","AegisOrbiters"=>"aegis","InvincibleBastion"=>"invincible",
                "SacredScriptures"|"InfernalLiturgy"=>"scriptures","BloodEmperorShroud"=>"astral",
                _=>return Err("worldfx-unrecognized-predicate-kind"),
            };
            (branch,INVENTORY,"weapon_presence",format!("weapons.kind:{kind}:bool:derived"),"weapons.kind")
        },
        _=>return Err("worldfx-role-outside-family"),
    };
    pass(f["id"]==s["id"]&&f["line"]==line&&f["source"]==LEAF&&f["owner"]==owner
         &&f["leaf"]==base_leaf&&f["mode"]=="read"&&f["epoch"]=="current-selected-frame"&&f["phase"]==PHASE
         &&s["branch"]==branch&&u(&s["hi_line"])?==line,"worldfx-owner-role-branch-epoch-phase")?;
    Ok(json!({"source":LEAF,"line":line,"span":[u(&s["column"])?,u(&s["hi_column"])?],
        "stable_id":st(&s["id"])?,"family":family,"branch":branch,"owner":owner,
        "mask":format!("view.boss.primary_world_fx.{mask}"),"leaf":typed,"mode":"read",
        "epoch":"current-selected-frame","slot":0,"phase":PHASE}))
}
fn binding(p:&Bundle,facts:&facts::Fx,a:&Value) -> Res<Vec<Value>> {
    let cfg=p.json("metadata/site-contract.json","proof")?;
    let sites=arr(&cfg["sites"])?;
    pass(sites.len()==facts.expected.len()&&sites.len()==23,"worldfx-actual-source-denominator")?;
    let rows=sites.iter().zip(facts.expected.iter()).map(|(s,f)|typed_role(f,s)).collect::<Res<Vec<_>>>()?;
    pass(a["known_records"]==json!(&rows),"worldfx-independent-role-or-phase")?;
    // Link the borrowed selected slot to its immediate, detached dependent copy,
    // not any other map(...) in this renderer.
    let prefix=syn::parse_file(&p.source("fx-body","fx")?).map_err(|_|"worldfx-fenced-render-parse")?;
    pass(facts::token(&prefix).contains("letextra_proj=world.bosses.boss_inventory[0].get_weapon(WeaponType::HolyHammer).map(|w|w.bonus_projectilesasusize).unwrap_or(0);"),
         "worldfx-selected-hammer-copy-source")?;
    Ok(rows)
}
fn row<'a>(d:&'a DocumentMut,table:&str,key:&str,id:&str)->Res<&'a Table> {
    let mut rows=d.get(table).and_then(|x|x.as_array_of_tables()).ok_or("worldfx-registry-table")?.iter()
        .filter(|t|t.get(key).and_then(|m|m.as_str())==Some(id));
    let got=rows.next().ok_or("worldfx-registry-row")?;
    pass(rows.next().is_none(),"worldfx-duplicate-registry-row")?;
    Ok(got)
}
fn values<'a>(t:&'a Table,k:&str)->Res<Vec<&'a str>> {
    t.get(k).and_then(|x|x.as_array()).ok_or("worldfx-registry-list")?.iter()
        .map(|v|v.as_str().ok_or("worldfx-registry-list-string")).collect()
}
fn unique<'a>(t:&'a Table,k:&str)->Res<BTreeSet<&'a str>> {
    let v=values(t,k)?;
    let s=v.iter().copied().collect::<BTreeSet<_>>();
    pass(s.len()==v.len(),"worldfx-duplicate-scope-entry")?;
    Ok(s)
}
fn note(roles:&[Value])->Res<String> {
    let mut text=String::from(HEADER);
    for r in roles {
        let c=arr(&r["span"])?;
        pass(c.len()==2&&r["mode"]=="read"&&r["phase"]==PHASE&&r["slot"]==0,"worldfx-note-shape")?;
        text.push_str(&format!("\n{}:{}:{}-{}|{}|{}|{}|{}|{}|read|{}|slot0|{}",
            st(&r["source"])?,u(&r["line"])?,u(&c[0])?,u(&c[1])?,st(&r["family"])?,st(&r["branch"])?,
            st(&r["owner"])?,st(&r["mask"])?,st(&r["leaf"])?,st(&r["epoch"])?,PHASE));
    }
    Ok(text)
}
// Fixed read-only section, with typed comparisons under Cargo's parse-only TOML features.
const ENVELOPE_TEXT: &[&str] = &[
    "checkpoint","source_epoch","query","order","apply","reduction","cfg","parallelism","ownership",
];
const PHASE_KEYS: &[&str] = &[
    "id","checkpoint","source_refs","reads","writes","source_epoch","query","order","apply",
    "reduction","cfg","parallelism","resources","ownership","scope_note",
];
const META_DATA: &str = "metadata/docs/architecture/data.toml";
const META_GRAPH: &str = "metadata/graph.json";
const META_LOCK: &str = "metadata/Cargo.lock";
const APPROVED: &[&str] = &[
    META_LOCK,"metadata/Cargo.toml",META_DATA,META_SYSTEMS,META_GRAPH,
    "metadata/sim/Cargo.toml","metadata/site-contract.json",
    "source/app-render-0.rs.part","source/boss-alias-0.rs.part","source/boss-inventory-0.rs.part",
    "source/boss-table-0.rs.part","source/boss-table-1.rs.part","source/boss-table-2.rs.part",
    "source/boss-table-3.rs.part","source/boss-table-4.rs.part",
    "source/fx-body-0.rs.part","source/fx-body-1.rs.part","source/match-view-0.rs.part",
    "source/render-frame-0.rs.part","source/render-mod-0.rs.part","source/slot-types-0.rs.part",
    "source/slot-types-1.rs.part","source/weapon-getters-0.rs.part",
    "source/weapon-getters-1.rs.part","source/weapon-getters-2.rs.part",
];

fn string_at<'a>(t:&'a Table,k:&str)->Res<&'a str> {
    t.get(k).and_then(|v|v.as_str()).ok_or("worldfx-registry-string")
}
fn table_fields(t:&Table,want:&[&str])->Res<()> {
    pass(t.len()==want.len() && want.iter().all(|k|t.get(k).is_some()),"worldfx-registry-field-set")
}
fn stable_phase_envelope(before:&Table,after:&Table)->Res<()> {
    table_fields(before,PHASE_KEYS)?;
    table_fields(after,PHASE_KEYS)?;
    for &k in ENVELOPE_TEXT {
        pass(string_at(before,k)?==string_at(after,k)?,"worldfx-write-order-or-phase-envelope-drift")?;
    }
    // Order is meaningful here; set equality cannot certify a fixed write envelope.
    pass(values(before,"writes")?==values(after,"writes")?,"worldfx-write-order-or-phase-envelope-drift")
}

#[derive(Copy,Clone,Debug,Eq,Ord,PartialEq,PartialOrd)]
enum Rule { Phase, Inventory, Roster, Count }

fn one_row<'a>(d:&'a DocumentMut,table:&str)->Res<&'a Table> {
    let mut rows=d.get(table).and_then(|v|v.as_array_of_tables())
        .ok_or("worldfx-authority-rule-row")?.iter();
    let only=rows.next().ok_or("worldfx-authority-rule-row")?;
    pass(rows.next().is_none(),"worldfx-authority-rule-row")?;
    Ok(only)
}
fn raw_refs(d:&DocumentMut)->Res<usize> {
    d.get("anchored_references").and_then(|v|v.as_integer())
        .and_then(|n|usize::try_from(n).ok()).ok_or("worldfx-authority-counter-type")
}
fn classify_rule(d:&DocumentMut)->Res<Rule> {
    pass(d.as_table().len()==1,"worldfx-authority-rule-root")?;
    if d.get("systems").is_some() {
        let s=one_row(d,"systems")?;
        table_fields(s,PHASE_KEYS)?;
        pass(string_at(s,"id")?==PHASE,"worldfx-authority-fx-row-identity")?;
        return Ok(Rule::Phase);
    }
    if d.get("dataset_system_join").is_some() {
        let r=one_row(d,"dataset_system_join")?;
        table_fields(r,&["dataset","systems"])?;
        unique(r,"systems")?;
        return match string_at(r,"dataset")? {
            INVENTORY=>Ok(Rule::Inventory), ROSTER=>Ok(Rule::Roster),
            _=>Err("worldfx-authority-reciprocal-owner"),
        };
    }
    raw_refs(d)?;
    Ok(Rule::Count)
}
fn authority_rules(a:&Value)->Res<BTreeMap<Rule,(DocumentMut,DocumentMut)>> {
    let rules=arr(&a["byte_rules"])?;
    pass(rules.len()==4,"worldfx-authority-rule-count")?;
    let mut all=BTreeMap::new();
    for rule in rules {
        keys(rule,&["before","after"])?;
        let parse=|k:&str| -> Res<DocumentMut> {
            st(&rule[k])?.parse().map_err(|_|"worldfx-authority-rule-toml")
        };
        let before=parse("before")?;
        let after=parse("after")?;
        let kind=classify_rule(&before)?;
        pass(kind==classify_rule(&after)?,"worldfx-authority-rule-role-drift")?;
        pass(all.insert(kind,(before,after)).is_none(),"worldfx-authority-duplicate-rule")?;
    }
    pass(all.len()==4,"worldfx-authority-rule-count")?;
    Ok(all)
}

fn reciprocal(
    g:&DocumentMut, owner:&str, before:&DocumentMut, after:&DocumentMut
)->Res<()> {
    let current=row(g,"dataset_system_join","dataset",owner)?;
    table_fields(current,&["dataset","systems"])?;
    let old=one_row(before,"dataset_system_join")?;
    let issued=one_row(after,"dataset_system_join")?;
    let got=values(current,"systems")?;
    let want=values(issued,"systems")?;
    pass(!unique(old,"systems")?.contains(PHASE),"worldfx-stock-reciprocal-already-present")?;
    // Required independently for each typed owner, before any pack-byte pin can mask it.
    pass(unique(current,"systems")?.contains(PHASE),"worldfx-reciprocal")?;
    pass(unique(issued,"systems")?.contains(PHASE)
        && want.iter().copied().filter(|v|*v!=PHASE).eq(values(old,"systems")?)
        && got==want,"worldfx-reciprocal-sibling-or-order-drift")
}

fn authority_asset_keys(v:&Value)->Res<()> {
    let pins=object(v)?;
    pass(pins.len()==APPROVED.len() && APPROVED.iter().all(|n|pins.contains_key(*n)),
         "worldfx-approved-capsule-set")?;
    for h in pins.values() {
        pass(pin(st(h)?),"worldfx-approved-capsule-pin")?;
    }
    Ok(())
}

fn bind_context_assets(view:&Bundle,context:&Value,auth:&Value)->Res<()> {
    let pins=&auth["pinned_projected_metadata_and_ordinary_sha256"];
    authority_asset_keys(pins)?;
    pass(view.policy["source_snapshot_sha256"]==context["candidate_snapshot_sha256"],
         "worldfx-policy-snapshot")?;
    // Cross-bind the named payload index to caller-supplied external context,
    // not merely to the origin authority's members or number of entries.
    for (path,key) in [(META_LOCK,"cargo_lock_sha256"),(META_GRAPH,"graph_projection_sha256"),
                      (META_DATA,"data_sha256"),(META_SYSTEMS,"systems_sha256")] {
        pass(view.asset_pin(path)==Some(st(&context[key])?),"worldfx-mixed-data-graph-lock-or-systems")?;
    }
    for &path in APPROVED {
        let expected=if path==META_SYSTEMS {st(&context["systems_sha256"])?} else {st(&pins[path])?};
        pass(view.asset_pin(path)==Some(expected),"worldfx-source-or-context-capsule-mixed")?;
    }
    Ok(())
}


fn require_scope_metadata(d:&DocumentMut,g:&DocumentMut,roles:&[Value],a:&Value)->Res<Value> {
    let fx=row(g,"systems","id",PHASE)?;
    let hud=row(g,"systems","id","P4.F2.hud")?;
    let rules=authority_rules(a)?;
    let (fx_before,fx_after)=rules.get(&Rule::Phase).ok_or("worldfx-authority-fx-missing")?;
    let old=row(fx_before,"systems","id",PHASE)?;
    let issued=row(fx_after,"systems","id",PHASE)?;
    stable_phase_envelope(old,issued)?;
    stable_phase_envelope(old,fx)?;
    pass(string_at(old,"scope_note")?.is_empty(),"worldfx-stock-role-note-already-present")?;
    let mut src=unique(old,"source_refs")?.into_iter().map(str::to_owned).collect::<BTreeSet<_>>();
    let mut reads=unique(old,"reads")?.into_iter().map(str::to_owned).collect::<BTreeSet<_>>();
    let mut owners=unique(old,"resources")?.into_iter().map(str::to_owned).collect::<BTreeSet<_>>();
    pass(roles.len()==23,"worldfx-actual-registry-denominator")?;
    for r in roles {
        pass(src.insert(format!("{}:{}",LEAF,u(&r["line"])?)),"worldfx-duplicate-source-anchor")?;
        reads.insert(st(&r["mask"])?.into());
        owners.insert(st(&r["owner"])?.into());
    }
    for (k,want) in [("source_refs",src),("reads",reads),("resources",owners)] {
        let got=unique(fx,k)?.into_iter().map(str::to_owned).collect::<BTreeSet<_>>();
        pass(got==want && values(fx,k)?==values(issued,k)?,"worldfx-actual-anchor-mask-or-owner")?;
    }
    let expected=note(roles)?;
    pass(string_at(fx,"scope_note")?==expected.as_str() && string_at(issued,"scope_note")?==expected.as_str()
        && a["scope_note"].as_str()==Some(expected.as_str()),"worldfx-actual-role-note-or-phase")?;
    for (owner,role) in [(ROSTER,Rule::Roster),(INVENTORY,Rule::Inventory)] {
        row(d,"datasets","id",owner)?;
        let (before,after)=rules.get(&role).ok_or("worldfx-authority-reciprocal-missing")?;
        reciprocal(g,owner,before,after)?;
    }
    pass(unique(hud,"resources")?.contains(INVENTORY)
        && unique(row(g,"dataset_system_join","dataset",INVENTORY)?,"systems")?.contains("P4.F2.hud"),
        "worldfx-hud-sibling-not-world-fx")?;
    let all=g.get("systems").and_then(|v|v.as_array_of_tables()).ok_or("worldfx-registry-table")?;
    let actual=all.iter().map(|s|values(s,"source_refs").map(|v|v.len())).collect::<Res<Vec<_>>>()?.into_iter().sum::<usize>();
    let (before,after)=rules.get(&Rule::Count).ok_or("worldfx-authority-counter-missing")?;
    pass(g.get("coverage_counts").and_then(|x|x.as_table()).and_then(|x|x.get("anchored_references")).and_then(|x|x.as_integer())==Some(actual as i64)
        && u(&a["expected_anchor_count"])?==actual && raw_refs(after)?==actual
        && raw_refs(before)?.checked_add(roles.len())==Some(actual),"worldfx-global-raw-anchor-counter")?;
    Ok(json!({"scoped_joins":23,"reciprocal_owners":2,"observed_catalog_anchor_count":actual,"native_compiler_matrix":false}))
}


pub fn verify(root:&Path, want_release:&str, want_context:&str, want_authority:&str) -> Res<Value> {
    pass(pin(want_release)&&pin(want_context)&&pin(want_authority),"worldfx-explicit-release-context-authority")?;
    let root=local_root(root)?;
    let rb=limited(&root,"world-fx-release.json",16_000)?;
    pass(hash(&rb)==want_release,"worldfx-release-sha")?;
    let e=canonical_json(&rb,"worldfx-release-json")?;
    keys(&e,&["kind","scope","policy_sha256","context","context_sha256","authority_sha256"])?;
    pass(e["kind"]==RELEASE && e["scope"]=="fx-registry-review" &&
         e["context_sha256"]==want_context && e["authority_sha256"]==want_authority,
         "worldfx-release-scope-or-stale")?;
    let raw=limited(&root,"world-fx-authority.json",80_000)?;
    pass(hash(&raw)==want_authority,"worldfx-independent-authority-sha")?;
    let auth=canonical_json(&raw,"worldfx-independent-authority-json")?;
    projection(&e["context"],&auth,want_context,want_authority)?;
    let view=Bundle::validate_in_local_root(root,st(&e["policy_sha256"])?)?;
    let context=&e["context"];
    bind_context_assets(&view,context,&auth)?;
    let cfg=graph::check(&view,"fx")?;
    let fx=facts::fx(&view)?;
    let rows=binding(&view,&fx,&auth)?;
    let data=graph::toml(&view,"metadata/docs/architecture/data.toml","registry")?;
    let systems=graph::toml(&view,META_SYSTEMS,"registry")?;
    Ok(json!({"verdict":"pass-reviewed-worldfx-registry-projection","review_only":true,
      "release_sha256":want_release,"expected_context_sha256":want_context,"independent_authority_sha256":want_authority,
      "source":fx.scope,"cfg":cfg,"registry":require_scope_metadata(&data,&systems,&rows,&auth)?,
      "producer_or_consumer_does_not_issue_authority":true,"whole_123_ready":false,"live_credits":0,
      "legacy_19_rerun":0,"compiler_matrix_ran":false,"ui_net_ci_or_game_run":false}))
}

#[cfg(test)]
mod tests {
    use super::*;
    fn timer()->(Value,Value) {
        (json!({"id":"x","source":LEAF,"line":278,"owner":ROSTER,"leaf":"boss_still_time",
          "mode":"read","epoch":"current-selected-frame","phase":PHASE}),
         json!({"id":"x","line":278,"family":"timer","branch":"meditation","expr":"world.bosses.boss_still_time[0]",
          "column":7,"hi_line":278,"hi_column":38}))
    }
    #[test] fn actual_timer_role_row_and_note() {
        let (f,s)=timer();let r=typed_role(&f,&s).unwrap();
        assert_eq!(r["leaf"],"boss_still_time:f32:copy");
        assert!(note(&[r]).unwrap().contains("|read|current-selected-frame|slot0|P4.F2.world_effects"));
    }
    #[test] fn wrong_aligned_owner_or_phase_is_not_a_join() {
        let (f,s)=timer();
        for (k,v) in [("owner",INVENTORY),("phase","P4.F2.hud"),("epoch","previous"),("mode","write")] {
            let mut f=f.clone();f[k]=json!(v);
            assert_eq!(typed_role(&f,&s),Err("worldfx-owner-role-branch-epoch-phase"));
        }
    }
    #[test] fn unknown_slot_or_generator_not_grandfathered() {
        let mut s=json!({"id":"x","line":313,"family":"predicate","branch":"fire","column":24,"hi_line":313,"hi_column":87,
            "expr":"world.bosses.boss_inventory[1].has_weapon(WeaponType::FireAura)"});
        assert_eq!(typed_role(&json!({}),&s),Err("worldfx-nonprimary-or-unknown-predicate"));
        s["expr"]=json!("world.bosses.boss_inventory[0].has_weapon(WeaponType::FutureGenerated)");
        assert_eq!(typed_role(&json!({}),&s),Err("worldfx-unrecognized-predicate-kind"));
    }
    // Synthetic TOML fixture feeds the same production parser and semantic function
    // directly; no digest/release gate can make these mutants pass accidentally.
    fn phase_text(src:&[String],reads:&[&str],owners:&[&str],note:&str)->String {
        format!(r#"[[systems]]
id = "{PHASE}"
checkpoint = "P4"
source_refs = {}
reads = {}
writes = ["view.hits","device.draw_commands"]
source_epoch = "current"
query = "selected"
order = "before captions"
apply = "paint"
reduction = "source iteration"
cfg = "ordinary"
parallelism = "serialized"
resources = {}
ownership = "frame.paint"
scope_note = {}
"#,json!(src),json!(reads),json!(owners),json!(note))
    }
    fn link(owner:&str,systems:&[&str])->String {
        format!("[[dataset_system_join]]\ndataset = {}\nsystems = {}\n",json!(owner),json!(systems))
    }
    fn fixture()->(DocumentMut,DocumentMut,DocumentMut,Vec<Value>,Value) {
        let data=format!("[[datasets]]\nid = {}\n[[datasets]]\nid = {}\n",json!(ROSTER),json!(INVENTORY));
        let mut src=vec![format!("{LEAF}:251")];
        let original_src=src.clone();
        let roles=(300..323).map(|line| {
            src.push(format!("{LEAF}:{line}"));
            let owner=if line<302 {ROSTER} else {INVENTORY};
            json!({"source":LEAF,"line":line,"span":[4,30],"family":"synthetic","branch":"synthetic","owner":owner,
                "mask":"view.synthetic","leaf":"synthetic:u8:copy","mode":"read","epoch":"current-selected-frame","slot":0,"phase":PHASE})
        }).collect::<Vec<_>>();
        let scope=note(&roles).unwrap();
        let fx0=phase_text(&original_src,&["view.original"],&["view.seed"],"");
        let fx1=phase_text(&src,&["view.original","view.synthetic"],&["view.seed",ROSTER,INVENTORY],&scope);
        let i0=link(INVENTORY,&["P4.F2.hud","P7.skills.offers"]);
        let i1=link(INVENTORY,&["P4.F2.hud",PHASE,"P7.skills.offers"]);
        let r0=link(ROSTER,&["P4.F2.markers"]);
        let r1=link(ROSTER,&["P4.F2.markers",PHASE]);
        let hud=format!("[[systems]]\nid = \"P4.F2.hud\"\nsource_refs = [\"src/render/hud.rs:1\"]\nresources = [{}]\n",json!(INVENTORY));
        let before=format!("{fx0}{hud}{i0}{r0}[coverage_counts]\nanchored_references = 2\n");
        let after=format!("{fx1}{hud}{i1}{r1}[coverage_counts]\nanchored_references = 25\n");
        let auth=json!({"scope_note":scope,"expected_anchor_count":25,"byte_rules":[
          {"before":fx0,"after":fx1},{"before":i0,"after":i1},{"before":r0,"after":r1},
          {"before":"anchored_references = 2\n","after":"anchored_references = 25\n"}]});
        (data.parse().unwrap(),before.parse().unwrap(),after.parse().unwrap(),roles,auth)
    }
    fn row_mut<'a>(d:&'a mut DocumentMut,t:&str,k:&str,id:&str)->&'a mut Table {
        d.get_mut(t).unwrap().as_array_of_tables_mut().unwrap().iter_mut()
          .find(|r|r.get(k).and_then(|x|x.as_str())==Some(id)).unwrap()
    }
    #[test] fn parsed_authority_and_registry_pass_but_stock_is_red() {
        let (d,stock,post,roles,a)=fixture();
        assert_eq!(require_scope_metadata(&d,&post,&roles,&a).unwrap()["scoped_joins"],23);
        assert_eq!(require_scope_metadata(&d,&stock,&roles,&a),Err("worldfx-actual-anchor-mask-or-owner"));
    }
    #[test] fn each_missing_reverse_is_rejected_beyond_pack_checks() {
        let (d,_,post,roles,a)=fixture();
        for owner in [ROSTER,INVENTORY] {
            let mut bad=post.clone();
            let r=row_mut(&mut bad,"dataset_system_join","dataset",owner);
            let arr=r.get_mut("systems").unwrap().as_array_mut().unwrap();
            let i=arr.iter().position(|v|v.as_str()==Some(PHASE)).unwrap();
            arr.remove(i);
            assert_eq!(require_scope_metadata(&d,&bad,&roles,&a),Err("worldfx-reciprocal"),"{owner}");
        }
    }
    #[test] fn reverse_edges_cannot_displace_an_existing_consumer() {
        let (d,_,mut post,roles,a)=fixture();
        let r=row_mut(&mut post,"dataset_system_join","dataset",INVENTORY);
        r.get_mut("systems").unwrap().as_array_mut().unwrap().remove(2);
        assert_eq!(require_scope_metadata(&d,&post,&roles,&a),Err("worldfx-reciprocal-sibling-or-order-drift"));
    }
    #[test] fn wrong_registry_forward_owner_or_phase_is_rejected() {
        let (d,_,post,roles,a)=fixture();
        for (key,expected) in [("resources","worldfx-actual-anchor-mask-or-owner"),("id","worldfx-registry-row")] {
            let mut bad=post.clone();
            let fx=row_mut(&mut bad,"systems","id",PHASE);
            if key=="resources" {fx.get_mut(key).unwrap().as_array_mut().unwrap().remove(1);}
            else {fx[key]=toml_edit::value("P4.F2.not_world_fx");}
            assert_eq!(require_scope_metadata(&d,&bad,&roles,&a),Err(expected));
        }
    }
    #[test] fn parse_only_text_and_ordered_write_envelope_is_mandatory() {
        let (d,_,post,roles,a)=fixture();
        for key in ["order","writes"] {
            let mut bad=post.clone();
            let fx=row_mut(&mut bad,"systems","id",PHASE);
            if key=="writes" {
                let items=fx.get_mut(key).unwrap().as_array_mut().unwrap();
                items.remove(0);
                items.push("view.hits");
            } else {fx[key]=toml_edit::value("after captions");}
            assert_eq!(require_scope_metadata(&d,&bad,&roles,&a),Err("worldfx-write-order-or-phase-envelope-drift"));
        }
        let mut bad=post.clone();
        row_mut(&mut bad,"systems","id",PHASE)["order"]=toml_edit::value(17);
        assert_eq!(require_scope_metadata(&d,&bad,&roles,&a),Err("worldfx-registry-string"));
    }
    #[test] fn rules_require_four_distinct_typed_roles() {
        let (_,_,_,_,canonical)=fixture();
        let cases=["object","short","repeat","swap_endpoint","wrong_phase"];
        for case in cases {
            let mut a=canonical.clone();
            let fx_before=a["byte_rules"][0]["before"].as_str().unwrap().to_owned();
            let inv=a["byte_rules"][1].clone();
            let expected=match case {
                "object"=> {a["byte_rules"]=json!({"before":fx_before});"manifest-type"}
                "short"=> {a["byte_rules"].as_array_mut().unwrap().pop();"worldfx-authority-rule-count"}
                "repeat"=> {a["byte_rules"][2]=inv;"worldfx-authority-duplicate-rule"}
                "swap_endpoint"=> {a["byte_rules"][2]["after"]=inv["after"].clone();"worldfx-authority-rule-role-drift"}
                _=> {a["byte_rules"][0]["before"]=json!(fx_before.replace(PHASE,"P4.F2.hud"));"worldfx-authority-fx-row-identity"}
            };
            assert_eq!(authority_rules(&a).err(),Some(expected),"{case}");
        }
    }
    #[test] fn same_count_substitution_is_not_the_approved_18_plus_7() {
        let mut p=json!({});
        for &key in APPROVED {p[key]=json!("a".repeat(64));}
        assert_eq!(authority_asset_keys(&p),Ok(()));
        p.as_object_mut().unwrap().remove("source/fx-body-0.rs.part");
        p["source/unapproved-0.rs.part"]=json!("a".repeat(64));
        assert_eq!(authority_asset_keys(&p),Err("worldfx-approved-capsule-set"));
    }


}
