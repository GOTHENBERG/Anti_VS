use crate::fence::*;
use quote::ToTokens;
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use syn::{
    Expr, ImplItem, Item, ItemFn,
    spanned::Spanned,
    visit::{self, Visit},
};
pub fn token(t: &impl ToTokens) -> String {
    t.to_token_stream()
        .to_string()
        .chars()
        .filter(|x| !x.is_whitespace())
        .collect()
}
fn file(b: &Bundle, cap: &str, scope: &str) -> Res<syn::File> {
    let f = syn::parse_file(&b.source(cap, scope)?).map_err(|_| "fragment-rust-parse")?;
    pass(f.attrs.is_empty(), "inner-attrs-needs-review")?;
    Ok(f)
}
fn only(f: syn::File) -> Res<Item> {
    pass(f.items.len() == 1, "extra-top-level-item")?;
    f.items.into_iter().next().ok_or("empty-fragment")
}
fn function(b: &Bundle, cap: &str, scope: &str, name: &str) -> Res<ItemFn> {
    let Item::Fn(f) = only(file(b, cap, scope)?)? else {
        return Err("expected-owner-function");
    };
    pass(
        f.sig.ident == name && f.attrs.is_empty(),
        "wrong-function-owner-cfg",
    )?;
    Ok(f)
}
fn fields(b: &Bundle, cap: &str, scope: &str, want: &[(&str, &str, &str)]) -> Res<()> {
    let f = file(b, cap, scope)?;
    let mut xs = BTreeMap::new();
    for i in &f.items {
        let Item::Struct(s) = i else {
            return Err("not-struct-declarations");
        };
        pass(s.attrs.is_empty(), "unexpected-struct-cfg")?;
        for f in &s.fields {
            let id = f.ident.as_ref().ok_or("unknown-field")?.to_string();
            pass(
                (f.attrs.is_empty()
                    || s.ident == "BossInventory"
                        && id == "has_used_phylactery_revive"
                        && f.attrs.len() == 1
                        && token(&f.attrs[0]) == "#[serde(alias=\"has_used_aegis_revive\")]")
                    && xs.insert((s.ident.to_string(), id), token(&f.ty)).is_none(),
                "duplicated-or-conditional-field",
            )?;
        }
    }
    for (ty, field, t) in want {
        pass(
            xs.get(&(ty.to_string(), field.to_string()))
                .is_some_and(|n| n == t),
            "typed-owner-field-drift",
        )?;
    }
    Ok(())
}
fn macro_check(b: &Bundle, cap: &str, scope: &str, expected: &str) -> Res<()> {
    let Item::Macro(m) = only(file(b, cap, scope)?)? else {
        return Err("expected-source-generator");
    };
    validate_generator_item(&m, expected)
}
fn validate_generator_item(m: &syn::ItemMacro, expected: &str) -> Res<()> {
    pass(
        m.attrs.is_empty()
            && token(&m.mac.path) == "super::table::packed_table"
            && token(&m.mac.tokens) == expected,
        "generator-role-or-type-drift",
    )
}
#[cfg(test)]
#[test]
fn unrecognized_table_generator_is_not_admitted_for_fx_review() {
    let known: syn::ItemMacro = syn::parse_str("super::table::packed_table!{Tiny,u32}").unwrap();
    assert_eq!(validate_generator_item(&known,"Tiny,u32"), Ok(()));
    let unknown: syn::ItemMacro = syn::parse_str("super::table::some_generator!{Tiny,u32}").unwrap();
    assert_eq!(validate_generator_item(&unknown,"Tiny,u32"), Err("generator-role-or-type-drift"));
}
fn methods(
    b: &Bundle,
    cap: &str,
    scope: &str,
    owner: &str,
) -> Res<BTreeMap<String, (String, String)>> {
    let Item::Impl(i) = only(file(b, cap, scope)?)? else {
        return Err("expected-inherent-impl");
    };
    pass(
        i.attrs.is_empty() && i.trait_.is_none() && token(&i.self_ty) == owner,
        "false-method-owner",
    )?;
    let mut d = BTreeMap::new();
    for z in &i.items {
        let ImplItem::Fn(f) = z else {
            return Err("unexpected-impl-member");
        };
        pass(
            f.attrs.is_empty()
                && d.insert(f.sig.ident.to_string(), (token(&f.sig), token(&f.block)))
                    .is_none(),
            "conditional-or-duplicate-getter",
        )?;
    }
    Ok(d)
}
fn bool_starts(x: &str, p: &str) -> bool {
    x.starts_with(p)
}
fn span(x: &impl Spanned) -> [usize; 4] {
    let a = x.span().start();
    let b = x.span().end();
    [a.line, a.column, b.line, b.column]
}
type NodeKey = ([usize; 4], String);
struct Observer {
    nodes: BTreeMap<NodeKey, (String, Vec<String>)>,
    guards: Vec<String>,
    bad: bool,
    intentional_world_binding: Option<usize>,
}
impl<'a> Visit<'a> for Observer {
    fn visit_expr(&mut self, x: &'a Expr) {
        match x {
            Expr::MethodCall(_) | Expr::Index(_) | Expr::Field(_) => {
                let expr = token(x);
                if bool_starts(&expr, "world.") {
                    self.nodes
                        .insert((span(x), expr.clone()), (expr, self.guards.clone()));
                }
            }
            Expr::Assign(x) => {
                let left = token(&x.left);
                if left == "world"
                    || left == "frame"
                    || left.starts_with("world.")
                    || left.starts_with("frame.")
                {
                    self.bad = true;
                }
            }
            _ => {}
        }
        visit::visit_expr(self, x);
    }
    fn visit_expr_if(&mut self, x: &'a syn::ExprIf) {
        self.visit_expr(&x.cond);
        self.guards.push(token(&x.cond));
        self.visit_block(&x.then_branch);
        self.guards.pop();
        if let Some((_, a)) = &x.else_branch {
            self.guards.push(format!("else {}", token(&x.cond)));
            self.visit_expr(a);
            self.guards.pop();
        }
    }
    fn visit_pat_ident(&mut self, a: &'a syn::PatIdent) {
        if (a.ident == "world" || a.ident == "frame")
            && Some(span(a)[0]) != self.intentional_world_binding
        {
            self.bad = true;
        }
        visit::visit_pat_ident(self, a);
    }
    fn visit_local(&mut self, a: &'a syn::Local) {
        if a.attrs.iter().any(|q| {
            q.path().is_ident("test")
                || q.path().is_ident("cfg_attr")
                || q.path().is_ident("cfg") && token(q) != "#[cfg(feature=\"allocation-profile\")]"
        }) {
            self.bad = true;
        }
        visit::visit_local(self, a);
    }
    fn visit_item(&mut self, _: &'a Item) {
        self.bad = true; /* stop at unexpected nested item */
    }
}
fn obs(f: &ItemFn, n: Option<usize>) -> Observer {
    let mut o = Observer {
        nodes: BTreeMap::new(),
        guards: vec![],
        bad: false,
        intentional_world_binding: n,
    };
    o.visit_block(&f.block);
    o
}
fn declared<'a>(
    d: &'a BTreeMap<String, (String, String)>,
    name: &str,
    s: &str,
    b: &str,
) -> Res<()> {
    pass(
        d.get(name).is_some_and(|z| z.0 == s && z.1 == b),
        "getter-signature-borrow-or-body",
    )
}
pub struct Fx {
    pub expected: Vec<Value>,
    pub scope: Value,
}
pub fn fx(p: &Bundle) -> Res<Fx> {
    let scope = "fx";
    let shaped = function(p, "fx-body", scope, "render_world_inner")?;
    pass(
        token(&shaped.sig).contains("frame:&RenderFrame<'_>"),
        "wrong-shared-frame",
    )?;
    let observed = obs(&shaped, Some(96));
    pass(!observed.bad, "receiver-shadow-or-rebind")?;
    let body = token(&shaped.block);
    pass(
        body.starts_with("{letworld=&frame.state;letnow=get_time();"),
        "wrong-frame-provenance",
    )?;
    pass(
        body.contains(
            "letplayers=Players::new(world.bosses,walks,time,cam_pos,cam_zoom.max(0.15));",
        ) && body.contains("letbx=players[0].at.x;letby=players[0].at.y;"),
        "position-provider-role",
    )?;
    fields(
        p,
        "match-view",
        scope,
        &[("MatchView", "bosses", "&'aBossRoster")],
    )?;
    fields(
        p,
        "render-frame",
        scope,
        &[("RenderFrame", "state", "MatchView<'a>")],
    )?;
    let Item::Use(s) = only(file(p, "boss-alias", scope)?)? else {
        return Err("boss-roster-alias");
    };
    pass(
        s.attrs.is_empty() && token(&s.tree) == "super::bosses::BossTableasBossRoster",
        "boss-roster-alias",
    )?;
    macro_check(
        p,
        "boss-table",
        scope,
        "BossTable,BossPlayerState,BossRef,BossMut,BossIterMut{copy{boss_still_time:f32,boss_mushroom_still_time:f32,}borrow{boss_inventory:BossInventory,}}",
    )?;
    fields(
        p,
        "boss-inventory",
        scope,
        &[
            ("BossInventory", "weapons", "Vec<WeaponSlot>"),
            ("BossInventory", "passives", "Vec<PassiveSlot>"),
            ("BossInventory", "astral_cloak_charges", "u8"),
        ],
    )?;
    fields(
        p,
        "slot-types",
        scope,
        &[
            ("WeaponSlot", "bonus_projectiles", "u32"),
            ("WeaponSlot", "kind", "WeaponType"),
            ("PassiveSlot", "kind", "PassiveType"),
            ("PassiveSlot", "level", "u8"),
        ],
    )?;
    let ms = methods(p, "weapon-getters", scope, "BossInventory")?;
    pass(ms.len() == 4, "getter-scope")?;
    declared(
        &ms,
        "has_weapon",
        "fnhas_weapon(&self,kind:WeaponType)->bool",
        "{self.weapons.iter().any(|w|w.kind==kind)}",
    )?;
    declared(
        &ms,
        "get_weapon",
        "fnget_weapon(&self,kind:WeaponType)->Option<&WeaponSlot>",
        "{self.weapons.iter().find(|w|w.kind==kind)}",
    )?;
    declared(
        &ms,
        "get_passive_level",
        "fnget_passive_level(&self,kind:PassiveType)->u8",
        "{self.passives.iter().find(|p|p.kind==kind).map(|p|p.level).unwrap_or(0)}",
    )?;
    declared(
        &ms,
        "get_twin_prism_projectiles",
        "fnget_twin_prism_projectiles(&self)->usize",
        "{self.get_passive_level(PassiveType::TwinPrism)asusize}",
    )?;
    let spec = p.json("metadata/site-contract.json", "proof")?;
    keys(
        &spec,
        &[
            "sites",
            "omitted_fx_lexical_prefix",
            "prior_fx_side_seal",
            "prior_combat_scoped_proposal",
            "historical_only_notes",
        ],
    )?;
    pass(
        pin(st(&spec["prior_fx_side_seal"])?) && pin(st(&spec["prior_combat_scoped_proposal"])?),
        "historical-proof-sha",
    )?;
    let bridge = &spec["omitted_fx_lexical_prefix"];
    keys(
        bridge,
        &[
            "lo",
            "hi",
            "archived_ast",
            "same_source_sha",
            "new_local_world_or_frame_binding_or_write",
        ],
    )?;
    pass(
        bridge["lo"] == 100
            && bridge["hi"] == 250
            && bridge["new_local_world_or_frame_binding_or_write"] == 0
            && pin(st(&bridge["archived_ast"])?)
            && bridge["same_source_sha"] == p.policy["sources"]["fx-body"]["full_sha256"],
        "historical-lexical-source-drift",
    )?;
    let lines = [
        278, 286, 287, 313, 314, 337, 353, 354, 383, 384, 385, 414, 415, 444, 445, 472, 473, 506,
        507, 509, 537, 538, 539,
    ];
    let rules = arr(&spec["sites"])?;
    pass(rules.len() == lines.len(), "frozen-fx-denominator")?;
    let inv = "world.bosses.boss_inventory[0].";
    let gate = |n: &str| format!("{inv}has_weapon(WeaponType::{n})");
    let mut effects = BTreeMap::new();
    let mut ids = BTreeSet::new();
    let mut links = vec![];
    for (s, &line) in rules.iter().zip(lines.iter()) {
        keys(
            s,
            &[
                "id",
                "line",
                "column",
                "hi_line",
                "hi_column",
                "expr",
                "family",
                "branch",
                "locator",
            ],
        )?;
        let id = st(&s["id"])?;
        pass(
            pin(id) && ids.insert(id) && s["line"] == line,
            "frozen-fx-id-or-line",
        )?;
        let a = &s["locator"];
        let hx = serde_json::to_vec(a).map_err(|_| "canonical-locator")?;
        pass(
            hash(&hx) == id
                && a["function"] == "render_world_inner"
                && a["file"] == "src/render/renderer.rs"
                && a["line"] == line
                && a["column"] == s["column"]
                && a["end_line"] == s["hi_line"]
                && a["end_column"] == s["hi_column"]
                && a["cfg_item_ancestors"] == json!([])
                && a["file_sha256"] == p.policy["sources"]["fx-body"]["full_sha256"],
            "frozen-fx-address-join",
        )?;
        let literal = st(&s["expr"])?;
        let (expected, group, leaf, guard) = match line {
            278 => (
                "world.bosses.boss_still_time[0]".into(),
                "timer",
                "boss_still_time",
                None,
            ),
            287 => (
                "world.bosses.boss_mushroom_still_time[0]".into(),
                "timer",
                "boss_mushroom_still_time",
                None,
            ),
            286 => (
                format!(
                    "{inv}get_passive_level(crate::ecs::components::inventory::PassiveType::SporeMushroom)"
                ),
                "passive",
                "passives.kind+level",
                None,
            ),
            313 | 314 | 337 | 353 | 383 | 414 | 444 | 472 | 506 | 507 | 539 => {
                let n = match line {
                    313 => "FireAura",
                    314 => "NetherBlaze",
                    337 => "BlizzardStorm",
                    353 => "BladeSquall",
                    383 => "HolyHammer",
                    414 => "LightBastion",
                    444 => "AegisOrbiters",
                    472 => "InvincibleBastion",
                    506 => "SacredScriptures",
                    507 => "InfernalLiturgy",
                    _ => "BloodEmperorShroud",
                };
                (
                    gate(n),
                    "predicate",
                    "weapons.kind",
                    if line == 539 {
                        Some(format!("{inv}astral_cloak_charges>0"))
                    } else {
                        None
                    },
                )
            }
            384 => (
                format!("{inv}get_weapon(WeaponType::HolyHammer)"),
                "weapon-ref",
                "weapons.kind+bonus_projectiles",
                Some(gate("HolyHammer")),
            ),
            354 | 385 | 415 | 445 | 473 | 509 => {
                let n = match line {
                    354 => gate("BladeSquall"),
                    385 => gate("HolyHammer"),
                    415 => gate("LightBastion"),
                    445 => gate("AegisOrbiters"),
                    473 => gate("InvincibleBastion"),
                    _ => "has_scriptures||has_liturgy".into(),
                };
                (
                    format!("{inv}get_twin_prism_projectiles()"),
                    "twin",
                    "passives.kind+level",
                    Some(n),
                )
            }
            537 | 538 => (
                format!("{inv}astral_cloak_charges"),
                "charges",
                "astral_cloak_charges",
                if line == 538 {
                    Some(format!("{inv}astral_cloak_charges>0"))
                } else {
                    None
                },
            ),
            _ => return Err("frozen-fx-address-join"),
        };
        pass(
            expected == literal && s["family"] == group,
            "same-type-owner-or-field-drift",
        )?;
        let idx = [
            line,
            u(&s["column"])?,
            u(&s["hi_line"])?,
            u(&s["hi_column"])?,
        ];
        let (_, guards) = observed
            .nodes
            .get(&(idx, expected))
            .ok_or("fx-source-atom-drift")?;
        pass(
            guards.as_slice() == guard.into_iter().collect::<Vec<_>>().as_slice(),
            "fx-branch-or-epoch-drift",
        )?;
        *effects.entry(group).or_insert(0) += 1;
        links.push(json!({"id":id,"source":"src/render/renderer.rs","line":line,"owner":if group=="timer" {"kernel.boss.roster"}else{"kernel.boss.inventory"},
    "leaf":leaf,"mode":"read","epoch":"current-selected-frame","phase":"P4.F2.world_effects"}));
    }
    // A detached field/branch result can never be credited as another storage writer.
    for p in [
        "ifworld.bosses.boss_still_time[0]>=1.2{",
        "ifworld.bosses.boss_mushroom_still_time[0]>=0.4&&mush_lvl>0{",
        "ifhas_fire_aura||has_nether_blaze{",
        "map(|w|w.bonus_projectilesasusize).unwrap_or(0)",
        "foriin0..blade_count{",
        "foriin0..hammer_count{",
        "foriin0..shield_count{",
        "foriin0..book_count{",
        "letbarrier_rad=36.0+(chargesasf32*4.0);draw_circle_lines(",
    ] {
        pass(body.contains(p), "fx-detached-value-or-sink-drift")?;
    }
    Ok(Fx {
        expected: links,
        scope: json!({"typed_source_sites":23,"read_families":effects,
     "authority_write_sites":0,"fresh_ast_and_declared_types":true,"historical_lexical_gap":bridge,"not_compiler":true}),
    })
}
pub fn combat(p: &Bundle) -> Res<Value> {
    let lane = "combat";
    let f = function(p, "combat-init", lane, "update_combat_with_presentation")?;
    pass(
        token(&f.sig).contains("world:&mutWorld"),
        "combat-owner-formal",
    )?;
    pass(!obs(&f, None).bad, "receiver-shadow-or-rebind")?;
    let row = f
        .block
        .stmts
        .iter()
        .filter(|s| span(*s)[0] == 420)
        .collect::<Vec<_>>();
    pass(
        row.len() == 1
            && token(row[0])
                == "letpestilence_lvl=world.directors.first().map_or(0,|d|d.grade_pestilence);",
        "combat-call-atomic-source-role",
    )?;
    fields(
        p,
        "director-owner",
        lane,
        &[("World", "directors", "super::directors::DirectorTable")],
    )?;
    macro_check(
        p,
        "director-column",
        lane,
        "DirectorTable,DirectorState,DirectorRef,DirectorMut,DirectorIterMut{copy{grade_pestilence:u32,}}",
    )?;
    let d = methods(p, "table-first", lane, "TableWitness")?;
    declared(
        &d,
        "first",
        "fnfirst(&self)->Option<RowWitness<'_>>",
        "{self.get(0)}",
    )?;
    Ok(
        json!({"fresh_source_sites":1,"owner":"kernel.director","role":"dp@now","typed":"shared first slot 0 → copy u32/zero", "source":"src/ecs/systems/combat.rs:420","phase":"P1.combat.init","not_all_init":true}),
    )
}
