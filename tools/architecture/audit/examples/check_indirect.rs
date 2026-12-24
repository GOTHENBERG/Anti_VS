//! S01.3 source witnesses for MobTable views, shared XP and level bonuses.
//! syn supplies construction + use sites; rustc supplies the World dispatch edges.
//! Do not infer writes from a mutable slice or a method name alone.
#![forbid(unsafe_code)]

use quote::ToTokens;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{collections::BTreeMap, env, fs, path::Path};
use syn::{
    Expr, File, ImplItem, ImplItemFn, Item, ItemFn, Stmt, Type,
    spanned::Spanned,
    visit::{self, Visit},
};

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

fn one<T>(mut found: impl Iterator<Item = T>, what: &str) -> Result<T> {
    let Some(first) = found.next() else {
        return Err(format!("missing {what}").into());
    };
    if found.next().is_some() {
        return Err(format!("ambiguous {what}").into());
    }
    Ok(first)
}

fn function<'a>(file: &'a File, name: &str) -> Result<&'a ItemFn> {
    one(
        file.items.iter().filter_map(|i| match i {
            Item::Fn(f) if f.sig.ident == name => Some(f),
            _ => None,
        }),
        name,
    )
}

fn method<'a>(file: &'a File, owner: &str, name: &str) -> Result<&'a ImplItemFn> {
    let methods = file.items.iter().filter_map(|i| match i {
        Item::Impl(i)
            if i.trait_.is_none()
                && matches!(
                    i.self_ty.as_ref(), Type::Path(p) if p.path.is_ident(owner)
                ) =>
        {
            Some(&i.items)
        }
        _ => None,
    });
    one(
        methods.flatten().filter_map(|item| match item {
            ImplItem::Fn(f) if f.sig.ident == name => Some(f),
            _ => None,
        }),
        name,
    )
}

fn pos(node: &impl Spanned) -> [usize; 2] {
    let p = node.span().start();
    [p.line, p.column + 1]
}

// Pin entire reviewed ASTs, not snippets: a changed binding, shadow, wrapper,
// guard, new use, macro or helper body requires review even with identical counts.
fn pin(node: &impl ToTokens) -> String {
    Sha256::digest(node.to_token_stream().to_string().as_bytes())
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

fn projection(file: &File, name: &str, view: &str) -> Result<Value> {
    let decl = one(
        file.items.iter().filter_map(|i| match i {
            Item::Struct(s) if s.ident == view => Some(s),
            _ => None,
        }),
        view,
    )?;
    let f = method(file, "MobTable", name)?;
    let [Stmt::Expr(Expr::Struct(init), None)] = f.block.stmts.as_slice() else {
        return Err(format!("review return path of {name}").into());
    };
    if !init.path.is_ident(view) || init.rest.is_some() || decl.fields.len() != init.fields.len() {
        return Err(format!("incomplete view {name}").into());
    }
    let mut columns = BTreeMap::new();
    for field in &decl.fields {
        let member = field.ident.as_ref().ok_or("unnamed member")?;
        let source = one(
            init.fields
                .iter()
                .filter(|v| matches!(&v.member, syn::Member::Named(id) if id == member)),
            &member.to_string(),
        )?;
        let (Type::Reference(ty), Expr::Reference(r)) = (&field.ty, &source.expr) else {
            return Err("not a direct reference".into());
        };
        let (Type::Slice(s), Expr::Field(col)) = (&*ty.elem, &*r.expr) else {
            return Err("not a slice projection".into());
        };
        let Expr::Field(group) = &*col.base else {
            return Err("missing table group".into());
        };
        if !matches!(&*group.base, Expr::Path(p) if p.path.is_ident("self"))
            || ty.mutability.is_some() != r.mutability.is_some()
        {
            return Err(format!("review projection of {member}").into());
        }
        let path = format!(
            "{}.{}",
            group.member.to_token_stream(),
            col.member.to_token_stream()
        );
        columns.insert(
            member.to_string(),
            json!({
                "path": path, "mutable": ty.mutability.is_some(), "at": pos(source),
                "type": s.elem.to_token_stream().to_string().replace(' ', ""),
            }),
        );
    }
    Ok(json!({"decl": pin(decl), "constructor": pin(f), "columns": columns}))
}

// Structural equality uses syn's extra-traits; coordinates are one-based.
// An exact local declaration distinguishes a read from an assignment LHS.
enum Needle {
    Local(Stmt),
    Expr(Expr),
}
struct Find {
    needle: Needle,
    hits: Vec<[usize; 2]>,
}

impl<'ast> Visit<'ast> for Find {
    fn visit_stmt(&mut self, s: &'ast Stmt) {
        if matches!(&self.needle, Needle::Local(expected) if expected == s) {
            self.hits.push(pos(s));
        }
        visit::visit_stmt(self, s);
    }

    fn visit_expr(&mut self, e: &'ast Expr) {
        if matches!(&self.needle, Needle::Expr(expected) if expected == e) {
            self.hits.push(pos(e));
        }
        visit::visit_expr(self, e);
    }
}

type Trace = BTreeMap<&'static str, Vec<[usize; 2]>>;

fn trace(block: &syn::Block, queries: &[(&'static str, &str, usize)]) -> Result<Trace> {
    let mut sites = BTreeMap::new();
    for &(key, query, count) in queries {
        let needle = if query.starts_with("let ") {
            Needle::Local(syn::parse_str(query)?)
        } else {
            Needle::Expr(syn::parse_str(query)?)
        };
        let mut scan = Find {
            needle,
            hits: vec![],
        };
        scan.visit_block(block);
        if scan.hits.len() != count || sites.insert(key, scan.hits).is_some() {
            return Err(format!("review {key} in block at {:?}", pos(block)).into());
        }
    }
    Ok(sites)
}

// The World declaration supplies coordinates and declared types for the
// scalar resources that cannot be looked up in a generated table schema.
fn world_fields(file: &File) -> Result<Value> {
    let world = one(
        file.items.iter().filter_map(|item| match item {
            Item::Struct(s) if s.ident == "World" => Some(s),
            _ => None,
        }),
        "World",
    )?;
    let mut fields = BTreeMap::new();
    for field in &world.fields {
        let id = field.ident.as_ref().ok_or("anonymous World field")?;
        let ty = field.ty.to_token_stream().to_string().replace(' ', "");
        if fields
            .insert(id.to_string(), (ty, id.span().start().line))
            .is_some()
        {
            return Err(format!("ambiguous World field {id}").into());
        }
    }
    Ok(json!(fields))
}

// The filtered iterator yields the same BossMut row to the loop body.
// Match the entire loop, including its guard and store, as one tree.
fn shared_xp(world: &File, inventory: &File) -> Result<Trace> {
    let grant = method(world, "World", "grant_shared_boss_xp")?;
    let add = method(inventory, "BossInventory", "add_xp")?;
    let mut trace_xp = trace(&grant.block, &[
        ("loop", "for player in self.bosses.iter_mut().filter(|player| player.boss_health.is_alive()) {
            *player.pending_level_ups += player.boss_inventory.add_xp(share);
        }", 1),
        ("pending", "*player.pending_level_ups += player.boss_inventory.add_xp(share)", 1),
    ])?;
    let stores = trace(
        &add.block,
        &[
            ("add", "self.current_xp += amount", 1),
            ("subtract", "self.current_xp -= self.xp_to_next_level", 1),
            ("level", "self.level += 1", 1),
            (
                "threshold",
                "self.xp_to_next_level = (self.xp_to_next_level * 1.30).round()",
                1,
            ),
        ],
    )?;
    trace_xp.extend(stores);
    Ok(trace_xp)
}

fn level_bonus(coop: &File) -> Result<Trace> {
    let bonus = function(coop, "apply_level_up_bonus")?;
    let pending = function(coop, "apply_pending_level_ups_with_presentation")?;
    let choice = function(coop, "apply_player_perk_choice_by_index_with_presentation")?;
    let mut effects = trace(
        &bonus.block,
        &[
            ("alive", "let was_alive = player.boss_health.is_alive();", 1),
            ("max", "player.boss_health.max += 40.0", 1),
            (
                "current",
                "player.boss_health.current = (player.boss_health.current + 30.0).min(player.boss_health.max)",
                1,
            ),
            ("armor", "player.boss_resistances.flat_armor += 0.5", 1),
        ],
    )?;
    let call = "apply_level_up_bonus(&mut player)";
    for (body, key, count) in [(pending, "pending_calls", 2), (choice, "choice_calls", 1)] {
        effects.extend(trace(&body.block, &[(key, call, count)])?);
    }
    Ok(effects)
}

fn main() -> Result<()> {
    let root = env::args_os().nth(1).ok_or("expected checkout root")?;
    let read = |file: &str| -> Result<File> {
        let bytes = fs::read_to_string(Path::new(&root).join("src/ecs").join(file))?;
        Ok(syn::parse_file(&bytes.replace("\r\n", "\n"))?)
    };
    let table = read("mobs.rs")?;
    let skills = read("systems/skills.rs")?;
    let coop = read("systems/coop.rs")?;
    let health = read("components/combat.rs")?;
    let ranged = function(&skills, "update_enemy_mob_attacks_with_presentation")?;
    let link = function(&coop, "update_soul_link_with_presentation")?;
    let slice = function(&coop, "slice_mob_on_soul_link")?;
    let alive = method(&health, "Health", "is_alive")?;
    let damage = method(&health, "Health", "take_damage")?;

    let range_uses = trace(
        &ranged.block,
        &[
            ("bind", "let mobs = world.mobs.attack_columns();", 1),
            ("tiers", "mobs.tiers.iter().enumerate()", 1),
            ("alive", "mobs.health[slot].is_alive()", 1),
            ("timer", "let timer = mobs.timers[slot];", 1),
            ("position", "let pos = mobs.positions[slot];", 1),
            ("target", "mobs.targets[slot]", 1),
            ("cooldown", "mobs.timers[slot] = cooldown", 1),
        ],
    )?;
    let link_uses = trace(
        &link.block,
        &[
            ("bind", "let mut mobs = world.mobs.health_geometry();", 1),
            ("positions", "let mob_positions = mobs.positions;", 1),
            ("grid", "mob_positions.get(slot)", 1),
            ("dense", "mob_positions.iter().enumerate()", 1),
            (
                "forward",
                "slice_mob_on_soul_link(presentation, &mut mobs, slot, pos, pos_a, pos_b, damage_slice)",
                2,
            ),
        ],
    )?;
    let slice_uses = trace(
        &slice.block,
        &[
            ("alive", "mobs.health[slot].is_alive()", 1),
            ("radius", "mobs.radii[slot]", 1),
            ("hit", "mobs.health[slot].take_damage(damage)", 1),
        ],
    )?;
    let hp_uses = trace(
        &damage.block,
        &[
            ("guard", "self.is_alive()", 1),
            ("before", "let before = self.current;", 1),
            ("write", "self.current = (before - amount).max(0.0)", 1),
            ("after", "before - self.current", 1),
        ],
    )?;
    let world = read("world.rs")?;
    let fields = world_fields(&world)?;
    let xp = shared_xp(&world, &read("components/inventory.rs")?)?;
    let bonus = level_bonus(&coop)?;
    let report = json!({
        "version": 1,
        "world_fields": fields,
        "shared_xp": xp,
        "level_bonus": bonus,
        "attack_columns": {
            "view": projection(&table, "attack_columns", "MobAttackColumns")?,
            "body": pin(ranged), "uses": range_uses,
        },
        "health_geometry": {
            "view": projection(&table, "health_geometry", "MobHealthGeometry")?,
            "body": pin(link), "uses": link_uses,
            "helper": pin(slice), "helper_uses": slice_uses,
            "take_damage": pin(damage), "hp_uses": hp_uses,
        },
        "is_alive": pin(alive),
        "alive_uses": trace(&alive.block, &[("positive", "self.current > 0.0", 1)])?,
    });
    println!("{report}");
    Ok(())
}
