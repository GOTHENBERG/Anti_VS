//! Opt-in S01.3 local guard, separate from the reviewed Combat/FX pack paths.
//! From the checkout root, with an external CARGO_TARGET_DIR:
//! cargo run --offline --locked -j1 --manifest-path tools/architecture/audit/Cargo.toml --example structural_membership -- .
//! Add --pools after the checkout path for the paired AcidPoolTable and
//! BlackHoleTable sites. This also admits pinned Movement, Coop, packed
//! append/extend/push and AcidPoolTable declaration slices.
//! Alternatively --gems-structures checks ten pinned operation locators
//! and their declared roles. It adds Coop and content/structures.rs; no
//! payload, retention predicate, K3 or runtime behavior is inferred.
//! Or --projectiles for the four named addition locators. Coop is hash-only;
//! the existing expiry check is shared. No payload or lifetime inference.
//! Or --roster-director for five Boss and three Director membership
//! links plus two control links. bosses.rs is hash-only. These are registry
//! roles, not a new body analysis or a claim about the guest projection.
//! Compare the reviewed, byte-pinned ordinary writer sites with the *current*
//! typed registry pair. Pins bind omitted text within the admitted containers;
//! review changes before admitting them. External type resolution and cfg
//! activation are not re-established by this example.
//! No Cargo graph, type or macro expansion proof: pair with the compiler witnesses.
//! Not an open-ended alias search, a guest/fixture scan or an S01.3 certificate.

#![forbid(unsafe_code)]

use sha2::{Digest, Sha256};
use std::{collections::BTreeSet, env, error::Error, fs, io::Read, path::Path};
use syn::{Expr, FnArg, ItemFn, Signature, Stmt, parse::Parser, parse_quote};
use toml_edit::{DocumentMut, Item, Table};

type Result<T> = std::result::Result<T, Box<dyn Error>>;

fn check(ok: bool, why: &str) -> Result<()> {
    if ok { Ok(()) } else { Err(why.to_owned().into()) }
}

fn digest(bytes: &[u8]) -> String {
    Sha256::digest(bytes).iter().map(|b| format!("{b:02x}")).collect()
}

// Fixed paths only. Check and project the same bounded buffer, never reopen it
// after hashing. No other part of a mixed Rust file is decoded or parsed.
fn read(root: &Path, name: &str) -> Result<Vec<u8>> {
    let mut path = root.to_owned();
    for part in name.split('/') {
        path.push(part);
        let meta = fs::symlink_metadata(&path)?;
        check(!meta.is_symlink(), "refuse symlink")?;
        #[cfg(windows)]
        {
            use std::os::windows::fs::MetadataExt;
            check(meta.file_attributes() & 0x400 == 0, "refuse reparse point")?;
        }
    }
    check(path.is_file() && path.canonicalize()? == path, "not a local regular file")?;
    const LIMIT: u64 = 2_000_000;
    let mut bytes = Vec::new();
    fs::File::open(&path)?.take(LIMIT + 1).read_to_end(&mut bytes)?;
    check(bytes.len() as u64 <= LIMIT, "oversized input")?;
    Ok(bytes)
}

struct Source(&'static str, Vec<u8>);
impl Source {
    fn admitted(root: &Path, name: &'static str, pin: &str) -> Result<Self> {
        let bytes = read(root, name)?;
        check(digest(&bytes) == pin, &format!("review required: {name} changed"))?;
        Ok(Self(name, bytes))
    }
    fn span(&self, first: usize, last: usize) -> Result<&str> {
        let mut lines = self.1.split_inclusive(|b| *b == b'\n');
        let start = lines.by_ref().take(first - 1).map(<[u8]>::len).sum::<usize>();
        let mut end = start;
        for _ in first..=last {
            let line = lines.next().ok_or("missing source line")?;
            check(line.ends_with(b"\n"), "partial source line")?;
            end += line.len();
        }
        Ok(std::str::from_utf8(&self.1[start..end])?)
    }
    fn line(&self, line: usize) -> Result<&str> {
        Ok(self.span(line, line)?.trim())
    }
    fn site(&self, line: usize) -> String {
        format!("{}:{line}", self.0)
    }
    fn stmt(&self, line: usize, want: Stmt) -> Result<String> {
        let got: Stmt = syn::parse_str(self.line(line)?)?;
        check(got == want, &format!("wrong call or binding: {}", self.site(line)))?;
        Ok(self.site(line))
    }
    fn field(&self, line: usize, want: &str) -> Result<()> {
        let field = self.line(line)?.strip_suffix(',').ok_or("incomplete field")?;
        check(
            syn::Field::parse_named.parse_str(field)? == syn::Field::parse_named.parse_str(want)?,
            "World storage type",
        )
    }
    fn signature(&self, line: usize) -> Result<Signature> {
        let head = self.line(line)?.strip_suffix('{').ok_or("expected function header")?;
        let parser = |p: syn::parse::ParseStream<'_>| {
            p.parse::<syn::Visibility>()?;
            p.parse::<Signature>()
        };
        Ok(parser.parse_str(head)?)
    }
}

fn world_arg(sig: &Signature, name: &str) -> Result<()> {
    let world: FnArg = parse_quote!(world: &mut World);
    check(
        sig.ident == name && sig.generics.params.is_empty() && sig.inputs.iter().filter(|x| **x == world).count() == 1,
        "expected the exact mutable World owner, not an inferred or generic receiver",
    )
}

enum Payload {
    Spawn(Expr),
    Clone,
    Hole,
}

// Credit only a direct, allocated World-table push in the named block.
// A similarly named scratch queue, another table or an alias is not one.
fn append(
    src: &Source,
    base: usize,
    block: &syn::Block,
    alloc: usize,
    at: usize,
    create: Payload,
) -> Result<String> {
    let mut allocated = false;
    let mut found = None;
    let allocation: Stmt = parse_quote!(let id = world.alloc_id(););
    let owner: Expr = match &create {
        Payload::Hole => parse_quote!(world.black_holes),
        _ => parse_quote!(world.mobs),
    };
    for stmt in &block.stmts {
        if *stmt == allocation {
            use syn::spanned::Spanned;
            check(!allocated && base + stmt.span().start().line - 1 == alloc, "allocator moved")?;
            allocated = true;
        }
        let Stmt::Expr(Expr::MethodCall(call), Some(_)) = stmt else { continue };
        if call.method != "push" {
            continue;
        }
        let line = base + call.method.span().start().line - 1;
        check(
            allocated
                && found.is_none()
                && *call.receiver == owner
                && call.turbofish.is_none()
                && call.args.len() == 1
                && line == at,
            "misplaced or indirect append",
        )?;
        let arg = &call.args[0];
        if let Payload::Spawn(expected) = &create {
            check(arg == expected, "spawn payload mismatch")?;
        } else {
            let Expr::Struct(row) = arg else { return Err("missing allocated row".into()) };
            let (kind, key, value): (syn::Path, &str, Expr) = match &create {
                Payload::Hole => {
                    (parse_quote!(crate::ecs::world::BlackHoleEntity), "owner_id", parse_quote!(bh.owner_id))
                }
                _ => (parse_quote!(crate::ecs::world::MobEntity), "owner_hero_id", parse_quote!(Some(owner_id))),
            };
            check(
                row.path == kind
                    && row.qself.is_none()
                    && row.rest.is_none()
                    && row
                        .fields
                        .iter()
                        .any(|f| matches!(&f.member, syn::Member::Named(n) if n == "id") && f.expr == parse_quote!(id))
                    && row.fields.iter().any(|f| {
                        matches!(&f.member, syn::Member::Named(n) if n == key) && f.expr == value
                    }),
                "row lacks allocated ID or owner",
            )?;
        }
        found = Some(src.site(line));
    }
    found.ok_or_else(|| "missing structural append".into())
}

fn owner_and_init(world: &Source, mob: &Source) -> Result<String> {
    check(
        world.line(423)? == "pub struct World {"
            && world.line(468)? == "impl World {"
            && mob.line(291)? == "impl MobTable {",
        "wrong declaration owner",
    )?;
    world.field(441, "pub mobs: MobTable")?;
    world.field(442, "pub projectiles: super::projectiles::ProjectileTable")?;
    let ctor: Signature = parse_quote!(fn with_rng(simulation_rng: Pcg32, is_headless: bool) -> Self);
    check(world.signature(680)? == ctor && world.line(681)? == "Self {", "not the typed World constructor")?;
    let init =
        world.line(698)?.strip_prefix("mobs: ").and_then(|s| s.strip_suffix(',')).ok_or("no World.mobs initializer")?;
    let call: Expr = syn::parse_str(init)?;
    check(call == parse_quote!(MobTable::with_capacity(3000)), "not the reviewed empty reserve")?;
    let capacity: syn::ImplItemFn = syn::parse_str(mob.span(292, 296)?)?;
    check(
        capacity.sig.ident == "with_capacity"
            && capacity.block
                == parse_quote!({
                    let mut table = Self::default();
                    table.reserve(capacity);
                    table
                }),
        "reserve must not create rows",
    )?;
    let reserve: syn::ImplItemFn = syn::parse_str(mob.span(314, 317)?)?;
    check(
        reserve.sig.ident == "reserve"
            && reserve.block
                == parse_quote!({
                    self.visible.reserve_columns(additional);
                    self.simulation.reserve_columns(additional);
                }),
        "the empty constructor must reserve both column groups, not append",
    )?;
    let push: Signature = parse_quote!(fn push(&mut self, mob: MobEntity));
    check(mob.signature(319)? == push, "wrong MobTable append method")?;
    Ok(world.site(698))
}

fn retire(combat: &Source, mob: &Source) -> Result<(String, String)> {
    world_arg(&combat.signature(1201)?, "collect_mob_deaths_and_drops")?;
    combat.stmt(1211, parse_quote!(let mobs = &mut world.mobs;))?;
    combat.stmt(1212, parse_quote!(let bosses = &mut world.bosses;))?;
    // Parse just the method selector. The callback body is deliberately NOT
    // captured; do not splice in a fake closure or infer effects from it.
    let prefix = combat.line(1214)?.strip_suffix("(|mob| {").ok_or("retire call header")?;
    let selector: Expr = syn::parse_str(prefix)?;
    check(selector == parse_quote!(mobs.remove_dead_with) && combat.line(1297)? == "});", "retirement receiver")?;
    let remove: syn::ImplItemFn = syn::parse_str(mob.span(379, 388)?)?;
    let slots: syn::ImplItemFn = syn::parse_str(mob.span(390, 401)?)?;
    let [Stmt::Expr(Expr::MethodCall(retain), Some(_))] = remove.block.stmts.as_slice() else {
        return Err("retirement delegate".into());
    };
    let this: Expr = parse_quote!(self);
    check(
        remove.sig.ident == "remove_dead_with"
            && *retain.receiver == this
            && retain.method == "retain_slots"
            && retain.args.len() == 1
            && slots.sig.ident == "retain_slots"
            && slots.block.stmts.last() == Some(&parse_quote!(self.truncate(write);)),
        "not the reviewed stable retain path",
    )?;
    combat.stmt(1305, parse_quote!(world.rebuild_spatial_grid();))?;
    Ok((mob.site(379), combat.site(1214)))
}

fn projectile_expiry(combat: &Source) -> Result<String> {
    let expiry: ItemFn = syn::parse_str(combat.span(1190, 1199)?)?;
    world_arg(&expiry.sig, "expire_projectiles")?;
    let [bind, Stmt::Expr(Expr::ForLoop(_), _), Stmt::Expr(Expr::MethodCall(call), Some(_))] =
        expiry.block.stmts.as_slice()
    else {
        return Err("unexpected projectile borrow lifetime".into());
    };
    let shots: Expr = parse_quote!(shots);
    let pred: Expr = parse_quote!(|shots, slot| shots.lifetime[slot] > 0.0 && shots.pierce[slot] > 0);
    let line = 1190 + call.method.span().start().line - 1;
    check(
        *bind == parse_quote!(let shots = &mut world.projectiles;)
            && *call.receiver == shots
            && call.method == "retain_by"
            && call.turbofish.is_none()
            && line == 1198
            && call.args.len() == 1
            && call.args[0] == pred,
        "unrecognized projectile membership operation",
    )?;
    Ok(combat.site(line))
}

fn row<'a>(doc: &'a DocumentMut, table: &str, id: &str) -> Result<&'a Table> {
    let key = if table == "dataset_system_join" { "dataset" } else { "id" };
    let mut rows = doc
        .get(table)
        .and_then(Item::as_array_of_tables)
        .ok_or("missing registry section")?
        .iter()
        .filter(|t| t.get(key).and_then(Item::as_str) == Some(id));
    let hit = rows.next().ok_or_else(|| format!("missing {table}: {id}"))?;
    check(rows.next().is_none(), &format!("duplicate {table}: {id}"))?;
    Ok(hit)
}

fn expect(t: &Table, key: &str, value: &str) -> Result<()> {
    check(t.get(key).and_then(Item::as_str) == Some(value), &format!("expected {key} = {value}"))
}

fn members<'a>(t: &'a Table, key: &str) -> Result<BTreeSet<&'a str>> {
    let list = t.get(key).and_then(Item::as_array).ok_or("missing registry list")?;
    let mut set = BTreeSet::new();
    for value in list {
        check(set.insert(value.as_str().ok_or("non-string registry member")?), "duplicate registry member")?;
    }
    Ok(set)
}

const POOLS: &str = "kernel.pools-and-holes";
const MOBS: &str = "kernel.mobs";
const SHOTS: &str = "kernel.projectiles";
const HP: &str = "kernel.mob.health-status-resistance";
const IDS: &str = "kernel.world.identity-and-contributors";
const DIRECTOR: &str = "kernel.director";
const GRID: &str = "kernel.spatial-grid";

fn phase(sys: &DocumentMut, id: &str, refs: &[&str], writes: &[&str], families: &[&str]) -> Result<()> {
    let t = row(sys, "systems", id)?;
    let phase = id.split_once('.').ok_or("bad phase")?.0;
    expect(t, "checkpoint", phase)?;
    expect(
        t,
        "ownership",
        match phase {
            "P1" => "World authoritative or declared sink/scratch, by field reference",
            "P2" => "scope-local; dataset/field as declared",
            "P6" | "P7" => "same canonically selected typed World/diagnostic owner",
            _ => return Err("unknown phase".into()),
        },
    )?;
    expect(
        t,
        "cfg",
        match id {
            "P1.dec.callback" => "callback_bound",
            "P1.skills.structures" | "P1.skills.heroes" | "P1.skills.personal" | "P1.skills.ranged"
            | "P1.skills.holes" | "P1.move.route" | "P1.move.pools" => "stock_and_diagnostic",
            "P1.combat.expire" | "P1.combat.mob_deaths" | "P1.combat.structure_deaths" | "P1.combat.xp" => {
                "living_combat"
            }
            "P2.frame.open" => "app, not qa-panel, Local / ordinary Host or Guest",
            "P2.frame.restart" => "app, not qa-panel, Authority Local or ordinary Host",
            "P2.ai.headless_init" => {
                "sim ordinary headless owner; train/evaluator controlled caller only and no training performed"
            }
            _ if phase == "P6" => {
                "common sim crate ordinary authority callback, app/headless when selected; diagnostic sensor ablation optional distinct"
            }
            _ if phase == "P7" => "ordinary authority shared sim crate, no external/codec branch",
            _ => return Err("unreviewed phase".into()),
        },
    )?;
    let anchors = members(t, "source_refs")?;
    let mask = members(t, "writes")?;
    let resources = members(t, "resources")?;
    for &r in refs {
        check(anchors.contains(r), &format!("{id}: missing {r}"))?;
    }
    for &w in writes {
        check(mask.contains(w), &format!("{id}: missing write {w}"))?;
        if let Some((name, _)) = w.split_once('@') {
            check(
                !mask.iter().any(|v| *v != w && v.split_once('@').is_some_and(|(n, _)| n == name)),
                "ambiguous P1 epoch",
            )?;
        }
    }
    for &family in families {
        let back = members(row(sys, "dataset_system_join", family)?, "systems")?;
        check(resources.contains(family) && back.contains(id), &format!("broken {family} <-> {id}"))?;
    }
    Ok(())
}

// Extra claims at any *selected* physical site also need review. This does
// not predict what happens at other sites or automatically trust aliases.
fn owners(sys: &DocumentMut, site: &str, expected: &[&str]) -> Result<()> {
    claimants(sys, "source_refs", site, expected)
}

fn claimants(sys: &DocumentMut, key: &str, site: &str, expected: &[&str]) -> Result<()> {
    let mut actual = BTreeSet::new();
    for t in sys.get("systems").and_then(Item::as_array_of_tables).ok_or("missing systems")?.iter() {
        let refs = t.get(key).and_then(Item::as_array).ok_or_else(|| format!("missing {key}"))?;
        if refs.iter().any(|v| v.as_str() == Some(site)) {
            check(actual.insert(t.get("id").and_then(Item::as_str).ok_or("missing system ID")?), "duplicate owner")?;
        }
    }
    check(actual == expected.iter().copied().collect::<BTreeSet<_>>(), &format!("unexpected owner set at {site}"))
}

fn storage<'a>(
    data: &'a DocumentMut,
    name: &str,
    family: &str,
    owner: &str,
    columns: i64,
) -> Result<BTreeSet<&'a str>> {
    let key = format!("storage.{name}");
    let physical = row(data, "physical_storage", &key)?;
    expect(physical, "storage_type", name)?;
    let tables = data.get("physical_storage").and_then(Item::as_array_of_tables).ok_or("missing storage list")?;
    check(
        tables.iter().filter(|t| {
            t.get("storage_type").and_then(Item::as_str) == Some(name)
                || (matches!(family, POOLS | "kernel.gems" | "kernel.structures")
                    && t.get("owner_authority").and_then(Item::as_str) == Some(owner))
        }).count() == 1,
        "storage declared under multiple IDs",
    )?;
    expect(physical, "current_family", family)?;
    expect(physical, "owner_authority", owner)?;
    let family_row = row(data, "datasets", family)?;
    let expected = match family {
        POOLS => BTreeSet::from(["storage.AcidPoolTable", "storage.BlackHoleTable"]),
        _ => BTreeSet::from([key.as_str()]),
    };
    check(
        physical.get("physical_columns").and_then(Item::as_integer) == Some(columns)
            && expected.contains(key.as_str())
            && members(family_row, "related_physical_storage_ids")? == expected,
        "wrong physical owner or width",
    )?;
    members(physical, "writer_anchors")
}

fn writer_claims(data: &DocumentMut) -> Result<Vec<BTreeSet<&str>>> {
    let tables = data.get("physical_storage").and_then(Item::as_array_of_tables).ok_or("missing storage list")?;
    tables.iter().map(|t| members(t, "writer_anchors")).collect()
}

fn coop_source(root: &Path) -> Result<Source> {
    Source::admitted(
        root,
        "src/ecs/systems/coop.rs",
        "f45bc52ffb44d613b928dcdad292a4c292f3b330e6b9cce577bf5ccb6158bf53",
    )
}

const ACID_SPAWN: &str = "P7.skills.weapon_scratch";

// Token trees, not a macro expander. In the reviewed packed_table! arm,
// append reserves the batch; only drained rows enter push. Overflow panics
// before updating next_id or inserting that row. No rollback claim.
fn acid_prepare(root: &Path, sys: &DocumentMut) -> Result<()> {
    let table = Source::admitted(
        root,
        "src/ecs/table.rs",
        "f10047d53c73084ff3dfaf07e64619051cc04ca99d89b6e2689b0be155701fd2",
    )?;
    let acid = Source::admitted(
        root,
        "src/ecs/acid_pools.rs",
        "27ff1c029446f6e8a4ec573ec69a0bedd153a6399cafba181d57bde6121e47e7",
    )?;
    // Wrap metasyntax as unexpanded tokens, preserving group boundaries,
    // punctuation and statement order while ignoring whitespace/comments.
    let tokens = |text: &str| syn::parse_str::<syn::ItemMacro>(&format!("reviewed! {{ {text} }}"));
    let packed = tokens(r"
        pub fn push(&mut self, entity: $entity) {
            $(let entity = {
                let $owner = &mut *self;
                let $incoming = entity;
                $prepare
            };)?
            self.reserve(1);
            self.$first.0.push(entity.$first);
            $(self.$copy.0.push(entity.$copy);)*
            $(self.$borrow.0.push(entity.$borrow);)*
        }
        pub fn extend(&mut self, entities: impl IntoIterator<Item = $entity>) {
            for entity in entities { self.push(entity); }
        }
        pub fn append(&mut self, entities: &mut Vec<$entity>) {
            self.reserve(entities.len());
            self.extend(entities.drain(..));
        }
    ")?;
    check(tokens(table.span(124, 143)?)? == packed, "packed append/extend/push path changed")?;
    let declaration = tokens(r#"
        super::table::packed_table! {
            AcidPoolTable, AcidPoolEntity, AcidPoolRef, AcidPoolMut, AcidPoolIterMut {
                copy {
                    id: usize, pos: Vec2, radius: f32, lifetime: f32, dps: f32,
                    corrosive: bool, is_director_source: bool, owner_boss_id: Option<u8>,
                }
                borrow {}
                resource { next_id: usize = 1, }
                prepare |table, pool| {
                    let mut pool = pool;
                    pool.id = table.next_id;
                    table.next_id = table.next_id.checked_add(1).expect("acid pool ID exhausted");
                    pool
                }
            }
        }
    "#)?;
    check(tokens(acid.span(4, 26)?)? == declaration, "AcidPoolTable prepare or columns changed")?;
    for line in [21, 22] {
        owners(sys, &acid.site(line), &[ACID_SPAWN])?;
    }
    expect(
        row(sys, "systems", ACID_SPAWN)?,
        "order",
        concat!(
            "serial inventory order, scoped per-ability target selection; staged shot/acid rows appended ",
            "and buffers returned once before next actor. AcidPoolTable prepare assigns the incoming id ",
            "from next_id and checked-increments the singleton before the packed push.",
        ),
    )
}

// Whole-file pins protect the gaps between reviewed bindings and uses.
// Only four operations count: a scratch push, a closure-local read,
// a mutable borrow and the separate next_id resource are not membership.
fn pool_membership(root: &Path, world: &Source, skills: &Source, data: &DocumentMut, sys: &DocumentMut) -> Result<()> {
    let coop = coop_source(root)?;
    let movement = Source::admitted(
        root,
        "src/ecs/systems/movement.rs",
        "4abdb73b29f1c024dcd2493a8d417ab12a9435f8968127003b44f35f698fe8ce",
    )?;
    world.field(447, "pub acid_pools: super::acid_pools::AcidPoolTable")?;
    world.field(448, "pub black_holes: super::black_holes::BlackHoleTable")?;
    let acid = storage(data, "AcidPoolTable", POOLS, &world.site(447), 8)?;
    let holes = storage(data, "BlackHoleTable", POOLS, &world.site(448), 10)?;
    let resource = row(sys, "authority_resources", "pools")?;
    expect(resource, "owner", "World.pool_and_hole_tables")?;
    expect(resource, "dataset", POOLS)?;
    expect(resource, "source", world.0)?;
    let resources = sys.get("authority_resources").and_then(Item::as_array_of_tables).ok_or("missing resources")?;
    let owners_of_pools = resources.iter().filter(|t| {
        t.get("owner").and_then(Item::as_str) == Some("World.pool_and_hole_tables")
    });
    check(
        resource.get("line").and_then(Item::as_integer) == Some(134) && owners_of_pools.count() == 1,
        "moved or ambiguous pool authority",
    )?;

    world_arg(&skills.signature(164)?, "update_skills_with_presentation")?;
    let personal = coop.stmt(
        331,
        parse_quote!(crate::ecs::systems::skills::update_skills_with_presentation(presentation, world, actor, dt);),
    )?;
    skills.stmt(204, parse_quote!(let mut new_acid_pools = std::mem::take(&mut world.scratch.skills.acid_pools);))?;
    let add_pool = skills.stmt(1646, parse_quote!(world.acid_pools.append(&mut new_acid_pools);))?;

    world_arg(&movement.signature(160)?, "update_movement_with_presentation")?;
    let dispatch = coop.stmt(
        422,
        parse_quote!(crate::ecs::systems::movement::update_movement_with_presentation(presentation, world, dt);),
    )?;
    phase(sys, "P1.move.route", &[&dispatch], &[], &["kernel.world.scope"])?;
    let borrow = movement.stmt(371, parse_quote!(let pools = &mut world.acid_pools;))?;
    let keep_pools = movement.stmt(405, parse_quote!(pools.retain_by(|pools, slot| pools.lifetime[slot] > 0.0);))?;
    check(acid.contains(borrow.as_str()), "missing pool borrow anchor (not a membership operation)")?;

    world_arg(&skills.signature(1952)?, "update_black_holes_with_presentation")?;
    let holes_pass = coop.stmt(
        339,
        parse_quote!(crate::ecs::systems::skills::update_black_holes_with_presentation(presentation, world, dt);),
    )?;
    let keep_holes =
        skills.stmt(1984, parse_quote!(world.black_holes.retain_by(|holes, slot| holes.duration[slot] > 0.0);))?;
    for (id, epoch, order) in [
        (
            "P7.movement.arcs_acid",
            "after current Projectile movement and before primary hazards; ordered authoritative lifetime lanes and late queue append",
            "ordered per source pool and candidates, stable lifetime retain; do not conflate arcs with presentation Age.",
        ),
        (
            "P7.skills.holes",
            "after SoulLink, before Hero/clone; current typed owner state by ID",
            "later hole sees earlier HP/pose, stable retain events separate from damage FIFO;",
        ),
    ] {
        let pass = row(sys, "systems", id)?;
        expect(pass, "source_epoch", epoch)?;
        expect(pass, "order", order)?;
    }

    // The shared hero entry was checked with the clone drain. Check the
    // separate queue and fresh World ID before crediting this push.
    let heroes = coop.stmt(
        340,
        parse_quote!(crate::ecs::systems::skills::update_heroes_and_clones_with_presentation(presentation, world, dt);),
    )?;
    skills.stmt(2043, parse_quote!(let mut scratch = std::mem::take(&mut world.scratch.skills.hero);))?;
    let binding: Stmt = syn::parse_str(skills.span(2044, 2046)?)?;
    check(
        binding == parse_quote!(let HeroScratch {
            hole_requests, clone_requests, proj_requests, cage_requests, absorb_gem_requests, hero_heals,
        } = &mut scratch;),
        "ambiguous hole scratch binding",
    )?;
    let Expr::ForLoop(requests) = syn::parse_str(skills.span(2241, 2255)?)? else {
        return Err("missing hole request drain".into());
    };
    check(
        *requests.pat == parse_quote!(bh)
            && *requests.expr == parse_quote!(hole_requests.drain(..))
            && requests.body.stmts.len() == 2,
        "unexpected hole request source or intervening statement",
    )?;
    let add_hole = append(skills, 2241, &requests.body, 2242, 2243, Payload::Hole)?;

    // The checked scalar update is not a fifth membership site or a ninth column.
    acid_prepare(root, sys)?;
    const NEXT: &str = "authority.acid.next_id";
    const FIELD: &str = "acid_pool.next_id";
    let counter = row(sys, "authority_resources", "acid_next_id")?;
    expect(counter, "dataset", POOLS)?;
    expect(counter, "owner", "AcidPoolTable")?;
    expect(counter, "type", "next_id:usize")?;
    expect(counter, "storage", "authority table-local singleton resource, not a column")?;
    expect(counter, "source", "src/ecs/acid_pools.rs")?;
    let hints = row(data, "datasets", POOLS)?.get("typed_member_hints").and_then(Item::as_array).ok_or("pool hints")?;
    let hint = hints.get(0).and_then(|v| v.as_inline_table()).ok_or("missing pool counter hint")?;
    let columns = members(row(data, "physical_storage", "storage.AcidPoolTable")?, "column_root_types")?;
    check(
        counter.get("line").and_then(Item::as_integer) == Some(18)
            && resources.iter().filter(|t| t.get("owner").and_then(Item::as_str) == Some("AcidPoolTable")).count() == 1
            && hints.len() == 1
            && hint.get("path").and_then(|v| v.as_str()) == Some("AcidPoolTable.next_id")
            && hint.get("rust_type").and_then(|v| v.as_str()) == Some("usize")
            && hint.get("source_path").and_then(|v| v.as_str()) == Some("src/ecs/acid_pools.rs")
            && hint.get("line").and_then(|v| v.as_integer()) == Some(18)
            && columns.len() == 8
            && columns.contains("id: usize")
            && columns.iter().all(|c| c.split_once(':').is_some_and(|(name, _)| name.trim() != "next_id")),
        "ambiguous pool counter or column",
    )?;
    let roles = BTreeSet::from([
        "pools", "authority.pool.spawn", "authority.pool.live", "authority.holes", "acid_next_id", NEXT, FIELD,
    ]);
    let scoped = |key: &str| roles.contains(key.split_once('@').map_or(key, |(base, _)| base));
    let mut seen_counter = false;
    for alias in sys.get("alias_sets").and_then(Item::as_array_of_tables).ok_or("missing alias sets")?.iter() {
        let name = alias.get("resource").and_then(Item::as_str).ok_or("missing alias name")?;
        let fields = members(alias, "canonical_fields")?;
        if name == NEXT {
            check(!seen_counter && fields == BTreeSet::from([FIELD]), "ambiguous pool counter alias")?;
            seen_counter = true;
        } else {
            check(!scoped(name) && !fields.into_iter().any(scoped), "unreviewed pool alias")?;
        }
    }
    check(seen_counter, "missing pool counter alias")?;
    let claims = writer_claims(data)?;
    for ((site, anchors), (writer, role, entry), (stage, epoch, call)) in [
        (
            (&add_pool, &acid),
            (ACID_SPAWN, "authority.pool.spawn", skills.site(164)),
            ("P1.skills.personal", "pools@now", &personal),
        ),
        (
            (&keep_pools, &acid),
            ("P7.movement.arcs_acid", "authority.pool.live", borrow),
            ("P1.move.pools", "pools@after_move", &keep_pools),
        ),
        (
            (&keep_holes, &holes),
            ("P7.skills.holes", "authority.holes", skills.site(1952)),
            ("P1.skills.holes", "pools@now", &holes_pass),
        ),
        (
            (&add_hole, &holes),
            ("P7.skills.hero_clone", "authority.holes", skills.site(2016)),
            ("P1.skills.heroes", "pools@now", &heroes),
        ),
    ] {
        let count = claims.iter().filter(|set| set.contains(site.as_str())).count();
        check(anchors.contains(site.as_str()) && count == 1, &format!("ambiguous physical writer: {site}"))?;
        let retain = site == &keep_pools || site == &keep_holes;
        for (id, write, read) in [(writer, role, role), (stage, epoch, "pools@now")] {
            let pass = row(sys, "systems", id)?;
            if retain && id == stage {
                expect(
                    pass,
                    "source_epoch",
                    "explicit before/current/active/derived/grant tags defined in phases and P1 editions",
                )?;
            }
            let counter = (id == ACID_SPAWN).then_some(NEXT);
            for (mask, access) in [("reads", retain.then_some(read)), ("writes", Some(write))] {
                let actual = members(pass, mask)?.into_iter().filter(|key| scoped(key)).collect::<BTreeSet<_>>();
                let expected = access.into_iter().chain(counter).collect::<BTreeSet<_>>();
                check(actual == expected, &format!("wrong pool {mask}: {id}"))?;
            }
        }
        if site == call {
            owners(sys, site, &[writer, stage])?;
        } else {
            owners(sys, site, &[writer])?;
        }
        phase(sys, writer, &[site, &entry], &[role], &[POOLS])?;
        phase(sys, stage, &[call], &[epoch], &[POOLS])?;
    }
    Ok(())
}

// Never decode a predicate or payload past an admitted literal prefix.
fn prefix(src: &Source, n: usize, want: &[u8]) -> Result<String> {
    let start = src.1.split_inclusive(|b| *b == b'\n').take(n - 1).map(<[u8]>::len).sum::<usize>();
    let tail = &src.1[start..];
    let indent = tail.iter().take_while(|&&b| b == b' ').count();
    check(tail[indent..].starts_with(want), &format!("wrong operation at {}", src.site(n)))?;
    Ok(src.site(n))
}

fn check_aliases<const N: usize>(
    sys: &DocumentMut, scoped: fn(&str) -> bool, label: &str, expected: [(&str, &[&str]); N],
) -> Result<()> {
    let mut aliases = std::collections::BTreeMap::from(expected);
    for a in sys.get("alias_sets").and_then(Item::as_array_of_tables).ok_or("missing aliases")?.iter() {
        let k = a.get("resource").and_then(Item::as_str).ok_or("alias name")?;
        let fields = members(a, "canonical_fields")?;
        if let Some(want) = aliases.remove(k) {
            check(fields == want.iter().copied().collect::<BTreeSet<_>>(), &format!("changed expansion: {k}"))?;
        } else {
            check(!scoped(k) && !fields.into_iter().any(scoped), &format!("duplicate or competing {label} alias"))?;
        }
    }
    check(aliases.is_empty(), &format!("missing {label} alias"))?;
    Ok(())
}

// Four J1 authority additions. Outer/entry addresses are pinned registry
// evidence, not fresh call or type resolution. Aliases are logical masks,
// not a count of physical columns. Expiry stays in the shared path.
fn projectile_additions(
    root: &Path, skills: &Source, combat: &Source, step: &str,
    data: &DocumentMut, sys: &DocumentMut, anchors: &BTreeSet<&str>,
) -> Result<()> {
    const SPAWN: &str = "authority.proj.spawn";
    let scoped = |s: &str| {
        let k = s.split_once('@').map_or(s, |p| p.0);
        ["pr", "proj", "projectile", "projectiles", SHOTS, "authority.proj", "world.proj",
         "authority.projectile", "world.projectile", "authority.projectiles", "world.projectiles"]
            .iter().any(|&p| k == p || k.strip_prefix(p).is_some_and(|r| r.starts_with('.')))
    };
    let all = &["proj.damage", "proj.damage_type", "proj.dead_or_live", "proj.faction", "proj.homing", "proj.id",
                "proj.life", "proj.owner", "proj.pierce", "proj.pos", "proj.prev_pos", "proj.vel"][..];
    check_aliases(sys, scoped, "pr", [
        (SPAWN, all), ("authority.proj.membership", all),
        ("authority.proj.damage", &["proj.damage", "proj.damage_type", "proj.id", "proj.owner",
            "proj.pierce", "proj.pos", "proj.prev_pos", "proj.vel"]),
        ("authority.proj.mobility", &["proj.dead_or_live", "proj.faction", "proj.homing", "proj.id",
            "proj.life", "proj.pierce", "proj.pos", "proj.prev_pos", "proj.vel"]),
    ])?;
    let resources = sys.get("authority_resources").and_then(Item::as_array_of_tables).ok_or("missing resources")?;
    check(resources.iter().filter(|r| {
        r.get("id").and_then(Item::as_str).is_some_and(scoped)
            || r.get("owner").and_then(Item::as_str) == Some("ProjectileTable")
            || r.get("dataset").and_then(Item::as_str) == Some(SHOTS)
            || (r.get("source").and_then(Item::as_str) == Some("src/ecs/world.rs")
                && matches!(r.get("line").and_then(Item::as_integer), Some(91 | 442)))
    }).count() == 1, "ambiguous pr authority")?;
    let physical = data.get("physical_storage").and_then(Item::as_array_of_tables).ok_or("missing storage")?;
    check(physical.iter().filter(|t| {
        t.get("owner_authority").and_then(Item::as_str) == Some("src/ecs/world.rs:442")
    }).count() == 1, "ambiguous ProjectileTable authority")?;
    let claims = writer_claims(data)?;
    let coop = coop_source(root)?;
    let push = b"world.projectiles.push(";
    for ((site, entry), (call, stage, mask), (writer, epoch)) in [
        ((prefix(skills, 1645, b"world.projectiles.append(")?, skills.site(164)),
         (coop.site(331), "P1.skills.personal", "pr@now"),
         ("P7.skills.weapon_scratch", "current selected actor, prior within actor positions/owner captured before source weapon iteration, global columns still current")),
        ((prefix(skills, 1720, push)?, skills.site(1658)),
         (coop.site(337), "P1.skills.ranged", "pr@now"),
         ("P7.skills.ranged", "after all per-Boss Skills, current Mob and current Boss positions with one target preview sample per chosen role")),
        ((prefix(skills, 2260, push)?, skills.site(2016)),
         (coop.site(340), "P1.skills.heroes", "pr@now"),
         ("P7.skills.hero_clone", "current after link and holes; copy living Boss target positions once on entry")),
        ((prefix(combat, 1314, push)?, combat.site(1201)),
         (step.to_owned(), "P1.combat.mob_deaths", "pr@after_combat"),
         ("P7.combat.mob_death", "after selected damage and projectile expiry; current dead/alive state, before structure/corpse")),
    ] {
        check(anchors.contains(site.as_str()) && claims.iter().filter(|s| s.contains(site.as_str())).count() == 1,
            &format!("missing or ambiguous ProjectileTable writer at {site}"))?;
        owners(sys, &site, &[writer])?;
        phase(sys, stage, &[&call], &[mask], &[SHOTS])?;
        phase(sys, writer, &[&entry, &site], &[SPAWN], &[SHOTS])?;
        for (id, write, source) in [
            (stage, mask, "explicit before/current/active/derived/grant tags defined in phases and P1 editions"),
            (writer, SPAWN, epoch),
        ] {
            let pass = row(sys, "systems", id)?;
            expect(pass, "source_epoch", source)?;
            check(!members(pass, "reads")?.into_iter().any(scoped)
                && members(pass, "writes")?.into_iter().filter(|k| scoped(k)).eq([write]),
                &format!("{id}: wrong projectile access"))?;
        }
    }
    Ok(())
}

// Exact local operation locators only. Caller labels in pinned files are
// registry evidence, not a new derivation of reachability or payload effects.
fn gem_structure_membership(
    root: &Path,
    [world, skills, combat, auth, ai, scene]: [&Source; 6],
    data: &DocumentMut,
    sys: &DocumentMut,
) -> Result<()> {
    const G: &str = "kernel.gems";
    const ST: &str = "kernel.structures";
    const HERO: &str = "P7.skills.hero_clone";
    const XP: &str = "P7.combat.gem_xp";
    const DEATH: &str = "P7.combat.structure_death";
    const RETIRE: &str = "P1.combat.structure_deaths";
    const PLACE: &str = "P7.command.place";
    const NEURAL: &str = "P6.AI1.director_neural_apply";
    const FALLBACK: &str = "P6.AI1.director_fallback_apply";
    const OPEN: &str = "P2.frame.open";
    const RESTART: &str = "P2.frame.restart";
    const SEED: &str = "P2.ai.headless_init";
    const GEM: &str = "authority.gem.membership";
    const SPAWN: &str = "authority.structure.spawn";
    const LAYOUT: &str = "world.structure.layout";
    const STATE: &str = "authority.structure.selected_state";
    const MEMBERS: &str = "authority.structure.membership";

    let scoped = |s: &str| {
        let k = s.split_once('@').map_or(s, |p| p.0);
        ["g", "st", "gem", "structure", G, ST, "authority.gem", "authority.structure", "world.gem", "world.structure"]
            .iter().any(|&p| k == p || k.strip_prefix(p).is_some_and(|r| r.starts_with('.')))
    };
    let all = &["structure.active", "structure.hp", "structure.id", "structure.kind", "structure.pos",
                "structure.radius", "structure.resistances", "structure.timers"][..];
    check_aliases(sys, scoped, "g/st", [
        (GEM, &["gem.id", "gem.magnet", "gem.pos", "gem.xp"][..]),
        ("authority.structure.alive_state", &["structure.active", "structure.hp", "structure.kind"][..]),
        (MEMBERS, all), (STATE, all), (SPAWN, all),
    ])?;

    let content = Source::admitted(root, "src/content/structures.rs",
        "13b01a79a772b7a3c111ee926ccdd96d4adba170272b2d3e55976837381206c0")?;
    world.field(443, "pub gems: super::gems::GemTable")?;
    world.field(446, "pub structures: super::structures::StructureTable")?;
    check(world.line(109)? == "pub struct SoulGemEntity {" && world.line(117)? == "pub struct StructureEntity {",
        "moved g/st declaration")?;
    let add = world.stmt(741, parse_quote!(self.gems.append(drops);))?;
    let clear = combat.stmt(1533, parse_quote!(world.gems.clear();))?;
    let keep = prefix(combat, 1615, b"gems.retain_by(|table, slot|")?;
    let pickup = prefix(combat, 1497, b"world.gems.retain_by(|gems, slot| {")?;
    let absorb = prefix(skills, 2223, b"world.gems.retain_by(|gems, slot| {")?;
    let retain = prefix(combat, 1337, b"world.structures.retain_live_or(|structures, slot| {")?;
    let cage = prefix(skills, 2321, b"world.structures.push(crate::ecs::world::StructureEntity {")?;
    let push = b"world.structures.push(StructureEntity {";
    let altar = prefix(&content, 303, push)?;
    let wall = prefix(&content, 394, push)?;
    let corners = prefix(&content, 439, push)?;

    let claims = writer_claims(data)?;
    let resources = sys.get("authority_resources").and_then(Item::as_array_of_tables).ok_or("missing resources")?;
    check(resources.iter().filter_map(|t| t.get("id")?.as_str()).filter(|k| scoped(k)).count() == 2,
        "unreviewed g/st resource ID")?;
    for (id, family, table, decl, field, ty, columns, sites) in [
        ("g", G, "GemTable", 109, 443, "id:usize/pos:Vec2/xp:f32/magnet:bool",
            &["id: usize", "pos: Vec2", "xp_value: f32", "is_magnet: bool"][..],
            [(&add, &[XP][..]), (&clear, &[XP][..]), (&keep, &[XP][..]), (&pickup, &[XP][..]), (&absorb, &[HERO][..])]),
        ("st", ST, "StructureTable", 117, 446, "id:usize/pos:Vec2/radius:f32/kind:u8/Health/active:bool+timers",
            &["id: usize", "pos: Vec2", "faction: Faction", "radius: f32", "structure_type: u8", "pulse_timer: f32",
              "spawn_timer: f32", "lifetime: f32", "max_lifetime: f32", "is_active: bool", "state_timer: f32",
              "health: Health", "resistances: Resistances"][..],
            [(&altar, &[PLACE, NEURAL, FALLBACK, OPEN, RESTART, SEED][..]), (&wall, &[PLACE][..]),
             (&corners, &[OPEN, RESTART, SEED][..]),
             (&cage, &[HERO][..]), (&retain, &[DEATH, RETIRE][..])]),
    ] {
        let r = row(sys, "authority_resources", id)?;
        expect(r, "owner", table)?;
        expect(r, "dataset", family)?;
        expect(r, "type", ty)?;
        expect(r, "storage", "authority/derived/compound as declared")?;
        expect(r, "source", world.0)?;
        let count = resources.iter().filter(|t| {
            t.get("owner").and_then(Item::as_str) == Some(table)
                || t.get("dataset").and_then(Item::as_str) == Some(family)
                || (t.get("source").and_then(Item::as_str) == Some(world.0)
                    && t.get("line").and_then(Item::as_integer).is_some_and(|n| n == decl || n == field as i64))
        }).count();
        check(count == 1 && r.get("line").and_then(Item::as_integer) == Some(decl), "ambiguous g/st owner")?;
        let anchors = storage(data, table, family, &world.site(field), columns.len() as i64)?;
        let physical = row(data, "physical_storage", &format!("storage.{table}"))?;
        let types = members(physical, "column_root_types")?;
        check(types == columns.iter().copied().collect::<BTreeSet<_>>(), "g/st schema")?;
        let mut listed = sites.iter().map(|p| p.0.as_str()).collect::<BTreeSet<_>>();
        check(listed.len() == 5, "duplicate g/st locator")?;
        // Exclude the single declared projection by its registry key, not an open-ended path filter.
        listed.insert(match id {
            "g" => "src/network/client_projection.rs:265",
            _ => "src/network/client_projection.rs:268",
        });
        check(anchors == listed, "unexpected g/st writer anchors")?;
        for (site, expected) in sites {
            check(claims.iter().filter(|s| s.contains(site.as_str())).count() == 1, "ambiguous g/st writer")?;
            owners(sys, site, expected)?;
        }
    }

    let bind = |id: &str, refs: &[&str], reads: &[&str], writes: &[&str], families: &[&str]| -> Result<()> {
        phase(sys, id, refs, writes, families)?;
        let pass = row(sys, "systems", id)?;
        if id.starts_with("P1.") {
            expect(pass, "source_epoch",
                "explicit before/current/active/derived/grant tags defined in phases and P1 editions")?;
        }
        for (mode, wanted) in [("reads", reads), ("writes", writes)] {
            let actual = members(pass, mode)?.into_iter().filter(|k| scoped(k)
                || matches!(k.split('@').next(),
                    Some("id" | "authority.identity" | "world.identity" | "combat.gem_drops"))
                || (id == XP && *k == "combat.nearby"));
            check(actual.collect::<BTreeSet<_>>() == wanted.iter().copied().collect::<BTreeSet<_>>(),
                &format!("{id}: wrong {mode}"))?;
        }
        Ok(())
    };
    let heroes = coop_source(root)?.stmt(340, parse_quote!(
        crate::ecs::systems::skills::update_heroes_and_clones_with_presentation(presentation, world, dt);
    ))?;
    bind("P1.skills.heroes", &[&heroes], &["g@now", "id@now"], &["st@now", "g@now", "id@now"], &[G, ST, IDS])?;
    bind(HERO, &[&skills.site(2016), &absorb, &cage], &["authority.gem.pos"],
        &[GEM, SPAWN, "authority.identity"], &[G, ST])?;
    let xp = combat.stmt(437, parse_quote!(distribute_gem_xp_and_level_ups(presentation, world, &mut scratch);))?;
    let drops = combat.stmt(1482,
        parse_quote!(world.append_dropped_gems(&mut scratch.dropped_gems, &mut scratch.nearby);))?;
    let first = combat.stmt(1626, parse_quote!(compress_gems_grid(gems, 70.0, boss_pos, keys);))?;
    let second = combat.stmt(1628, parse_quote!(compress_gems_grid(gems, 140.0, boss_pos, keys);))?;
    bind("P1.combat.xp", &[&xp], &["g@after_move"], &["g@after_combat", "id@after_combat"], &[G, IDS])?;
    // A collision can rewrite a staged drop ID. The large-batch path also
    // builds a temporary sorted ID index in nearby before the append.
    let assign = world.stmt(739, parse_quote!(self.assign_drop_ids(drops, Some(external_ids));))?;
    let reset = world.stmt(740, parse_quote!(external_ids.clear();))?;
    let rewrite = world.stmt(770, parse_quote!(gem.id = self.next_reward_gem_id;))?;
    bind(XP, &[&combat.site(1479), &drops, &assign, &reset, &rewrite, &add, &combat.site(1485), &pickup, &clear,
               &combat.site(1572), &keep, &combat.site(1620), &first, &second],
        &["authority.gem.pos", "authority.gem.xp", "authority.gem.magnet", "combat.gem_drops",
          "authority.identity", "combat.nearby"],
        &[GEM, "authority.gem.pos", "authority.gem.xp", "authority.identity", "combat.gem_drops", "combat.nearby"],
        &[G, IDS, "sim.combat.scratch.dropped_gems", "sim.combat.scratch.nearby"])?;
    let retire = combat.stmt(434,
        parse_quote!(collect_structure_deaths_and_rewards(presentation, world, &mut scratch);))?;
    bind(RETIRE, &[&retire, &retain], &["st@after_combat", "id@after_combat"],
        &["st@after_combat", "id@after_combat"], &[ST, IDS])?;
    // Three reward arms stage drops in scratch. Only the later XP phase
    // appends those rows to GemTable; keep GEM out of this write set.
    let drop_at = |line| prefix(combat, line, b"dropped_gems.push(SoulGemEntity {");
    bind(DEATH, &[&combat.site(1334), &retain, &drop_at(1383)?, &drop_at(1395)?, &drop_at(1449)?],
        &[STATE, "authority.structure.hp", "authority.structure.credits"],
        &[MEMBERS, STATE, "authority.structure.hp", "authority.structure.credits", "combat.gem_drops"],
        &[ST, IDS, "sim.combat.scratch.dropped_gems"])?;
    bind(PLACE, &[&auth.site(355), &wall, &auth.site(377), &altar], &[STATE],
        &[SPAWN, "authority.identity"], &[ST, IDS])?;
    for (id, line) in [(NEURAL, 317), (FALLBACK, 467)] {
        bind(id, &[&ai.site(line), &altar], &[LAYOUT], &[LAYOUT, "world.identity"], &[ST])?;
    }
    for (id, src, a, b) in [(OPEN, scene, 45, 50), (SEED, ai, 195, 196)] {
        bind(id, &[&src.site(a), &altar, &src.site(b), &corners], &[], &[SPAWN], &[ST])?;
    }
    // This is a new Authority World, not a clear or a command applied to
    // the previous one. The common pass also checks the exact assignment.
    let restart: Expr = syn::parse_str(scene.span(61, 67)?)?;
    let guarded: Expr = parse_quote! {
        if let Self::Authority(world, presentation) = self {
            driver.begin_match();
            (*world, *presentation) = Self::new_world(settings, role, world.match_rules, model);
            for command in driver.rejoin_commands() {
                anti_vs_sim::authority::execute_command_with_presentation(presentation, world, command);
            }
        }
    };
    check(restart == guarded, "Authority restart branch/order")?;
    let initial: Stmt = syn::parse_str(scene.span(45, 49)?)?;
    let spawn: Stmt = parse_quote! {
        spawn_blood_altar_with_presentation(
            &mut presentation, &mut world,
            Vec2::new(MAP_WIDTH * 0.5 - 280.0, MAP_HEIGHT * 0.5),
        );
    };
    check(initial == spawn, "Authority initial altar")?;
    let relay = content.stmt(269, parse_quote!(
        spawn_tier_altar_with_presentation(presentation, world, pos, 1);
    ))?;
    let obelisks = scene.stmt(50, parse_quote!(spawn_corner_obelisks(&mut world);))?;
    bind(RESTART, &[&scene.site(40), &scene.site(45), &scene.site(47), &obelisks,
                    &scene.site(61), &scene.site(63), &relay, &altar, &corners],
        &[], &[SPAWN], &[ST])?;
    Ok(())
}

// Authority membership links on reviewed bytes, not a new census of method
// bodies. BossRoster aliases BossTable. Only fresh World::with_rng names the
// primary in slot 0 and singleton Director 1; no generic ordering or row cap.
// The common path has already joined each acquisition to its own caller.
fn roster_director(
    root: &Path, [world, auth, ai]: [&Source; 3], acquire: [&str; 3],
    data: &DocumentMut, sys: &DocumentMut,
) -> Result<()> {
    const BOSS: &str = "kernel.boss.roster";
    const ROSTER: &str = "authority.boss.roster";
    const CONTROL: &str = "authority.boss.control";
    const SINGLE: &str = "authority.director.membership";
    const JOIN: &str = "P7.command.join";
    const LEAVE: &str = "P7.command.leave";
    let [open, restart, seed] = acquire;
    // Hash only. The original :70 and :101 locators precede the schema witness.
    let bosses = Source::admitted(root, "src/ecs/bosses.rs",
        "53e3596873364e643fc863bc1fc9503a40d0282e4fe4ea016bd7e022c2cbdce2")?;
    let (primary, tail, one) = (bosses.site(70), bosses.site(101), world.site(706));
    let (update, leave) = (auth.site(402), auth.site(432));
    let physical = data.get("physical_storage").and_then(Item::as_array_of_tables).ok_or("missing storage")?;
    check(!physical.iter().any(|t| t.get("storage_type").and_then(Item::as_str) == Some("BossRoster")),
        "BossRoster aliases BossTable, not a second storage")?;
    let claims = writer_claims(data)?;
    for (name, family, owner, width, sites) in [
        ("BossTable", BOSS, world.site(424), 38, [primary.as_str(), tail.as_str()]),
        // The excluded projection is a registry key only. Never open that file.
        ("DirectorTable", DIRECTOR, world.site(451), 19, [one.as_str(), "src/network/client_projection.rs:253"]),
    ] {
        let writers = storage(data, name, family, &owner, width)?;
        check(writers == BTreeSet::from(sites) && physical.iter().filter(|t| {
            t.get("owner_authority").and_then(Item::as_str) == Some(owner.as_str())
        }).count() == 1, &format!("ambiguous owner or changed anchors: {name}"))?;
    }
    for (site, expected) in [(&primary, 1), (&tail, 1), (&one, 1), (&update, 0), (&leave, 0)] {
        check(claims.iter().filter(|s| s.contains(site.as_str())).count() == expected,
            &format!("changed writer classification: {site}"))?;
    }
    // Only these systems carry the two named membership write masks.
    claimants(sys, "writes", ROSTER, &[open, restart, seed, JOIN])?;
    claimants(sys, "writes", SINGLE, &acquire)?;
    owners(sys, &primary, &acquire)?;
    owners(sys, &one, &acquire)?;
    owners(sys, &tail, &[seed, JOIN])?;
    owners(sys, &ai.site(178), &[seed])?;
    owners(sys, &auth.site(400), &[JOIN])?;
    owners(sys, &update, &[JOIN])?;
    owners(sys, &leave, &[LEAVE])?;

    let scoped = |s: &str| {
        let k = s.split_once('@').map_or(s, |p| p.0);
        ["boss", "director", BOSS, DIRECTOR, "authority.boss", "authority.director", "world.boss", "world.director"]
            .iter().any(|&p| k == p || k.strip_prefix(p).is_some_and(|r| r.starts_with('.')))
    };
    check_aliases(sys, scoped, "roster/director", [
        ("authority.boss.motion", &["boss.motion", "boss.pos", "boss.vel"][..]),
        (ROSTER, &["boss.control", "boss.hp", "boss.id", "boss.inventory", "boss.motion", "boss.offer",
            "boss.pending", "boss.pos", "boss.resistances", "boss.revive", "boss.skills", "boss.status", "boss.vel"][..]),
    ])?;
    let bind = |id: &str, refs: &[&str], epoch: &str, reads: &[&str], writes: &[&str], families: &[&str]| -> Result<()> {
        phase(sys, id, refs, writes, families)?;
        let t = row(sys, "systems", id)?;
        expect(t, "source_epoch", epoch)?;
        for (key, expected) in [("reads", reads), ("writes", writes)] {
            let actual = members(t, key)?.into_iter().filter(|s| scoped(s)).collect::<BTreeSet<_>>();
            check(actual == expected.iter().copied().collect::<BTreeSet<_>>(), &format!("{id}: changed roster/director {key}"))?;
        }
        Ok(())
    };
    for (id, epoch) in [
        (open, "match boundary"),
        (restart, "replace old owner with new epoch"),
        (seed, "new seeded World before first authoritative tick"),
    ] {
        bind(id, &[&world.site(682), &world.site(698), &primary, &one], epoch, &[], &[ROSTER, SINGLE], &[BOSS, DIRECTOR])?;
    }
    // Evaluator setup append is distinct from the primary and from a command.
    phase(sys, seed, &[&ai.site(178), &world.site(474), &tail], &[ROSTER], &[BOSS])?;
    bind(JOIN, &[&auth.site(400), &world.site(474), &tail, &update], "current ordinary typed role join lifecycle",
        &["authority.boss.id", ROSTER], &[ROSTER, CONTROL], &[BOSS])?;
    bind(LEAVE, &[&auth.site(431), &leave], "current ordinary typed roster departure action",
        &["authority.boss.id", CONTROL], &[CONTROL], &[BOSS])
}

fn main() -> Result<()> {
    let mut args = env::args_os().skip(1);
    let usage = "usage: structural_membership <checkout> [--pools | --gems-structures | --projectiles | --roster-director]";
    let root = fs::canonicalize(args.next().ok_or(usage)?)?;
    enum Mode { Common, Pools, GemsStructures, Projectiles, RosterDirector }
    let mode = match args.next() {
        None => Mode::Common,
        Some(flag) if flag == "--pools" => Mode::Pools,
        Some(flag) if flag == "--gems-structures" => Mode::GemsStructures,
        Some(flag) if flag == "--projectiles" => Mode::Projectiles,
        Some(flag) if flag == "--roster-director" => Mode::RosterDirector,
        _ => return Err(usage.into()),
    };
    check(args.next().is_none() && root.is_dir(), usage)?;
    let root = &root;

    // Map is historical context, never the source of physical sites. The
    // writable TOMLs are compared structurally; do not self-approve new pins.
    Source::admitted(
        root,
        "docs/DOD_SOA_ECS_INVENTORY.md",
        "f248f137ffe47ff1bfc148d23e0fe77bb6f349bc626f439f1297889d03e5eaa5",
    )?;
    let data_bytes = read(root, "docs/architecture/data.toml")?;
    let data: DocumentMut = std::str::from_utf8(&data_bytes)?.parse()?;
    let sys: DocumentMut = std::str::from_utf8(&read(root, "docs/architecture/systems.toml")?)?.parse()?;
    expect(sys.as_table(), "data_catalog_sha256", &digest(&data_bytes))?;

    let world =
        Source::admitted(root, "src/ecs/world.rs", "2fab6e65fc1d468c85e1955957d18887f157f20d74dfa12eb30b16b7f0f04dff")?;
    let mob =
        Source::admitted(root, "src/ecs/mobs.rs", "1f5e54c20135b345e827839e649f0ed1e6a47f1bb906d29e1aedcfcdc5d921ec")?;
    let content = Source::admitted(
        root,
        "src/content/mobs.rs",
        "17575e2e2f1b7ba9b99f0a2f0661860c0aa91d7d233968f09cda9e04101cf762",
    )?;
    let skills = Source::admitted(
        root,
        "src/ecs/systems/skills.rs",
        "1f81a4d45a1f27c00f4a14ca9d6b64c001be571a233f54dae5d9e8ef406a8b64",
    )?;
    let combat = Source::admitted(
        root,
        "src/ecs/systems/combat.rs",
        "a08aaa17cea92f92a81a5880dfa837eb35afbadcb4e2685c2dd97fc4b1583f88",
    )?;
    let scene = Source::admitted(
        root,
        "src/play_scene.rs",
        "003ace4a745bd386922e4980b17b09df4335a1165b3e01ad79ee73e429ade181",
    )?;
    let ai = Source::admitted(
        root,
        "src/ai/simulation.rs",
        "6d1e29a453dea40443507f99cd3d9009ef1e07aefde0dfaa09205c0b7ba67ca4",
    )?;
    let auth =
        Source::admitted(root, "src/authority.rs", "38f394ee2b6e2a7d1705e4ed9516a0ce8fe45eaa7792925af72adf12894e0cbe")?;

    let empty = owner_and_init(&world, &mob)?;
    let arc: ItemFn = syn::parse_str(content.span(474, 500)?)?;
    world_arg(&arc.sig, "spawn_squad_arc_at")?;
    let Some(Stmt::Expr(Expr::ForLoop(per_slot), _)) = arc.block.stmts.last() else {
        return Err("expected squad loop".into());
    };
    let squad = append(
        &content,
        474,
        &per_slot.body,
        487,
        498,
        Payload::Spawn(parse_quote!(spawn.create(id, Some(target_boss_id), spawn_pos, is_elite))),
    )?;
    let single: ItemFn = syn::parse_str(content.span(513, 531)?)?;
    world_arg(&single.sig, "spawn_single_mob_at_pos_with_elite")?;
    let targeted = append(
        &content,
        513,
        &single.block,
        522,
        526,
        Payload::Spawn(parse_quote!(spawn.create(id, None, clamped_pos, is_elite))),
    )?;
    world_arg(&skills.signature(2016)?, "update_heroes_and_clones_with_presentation")?;
    let Expr::ForLoop(clones) = syn::parse_str(skills.span(2279, 2309)?)? else {
        return Err("missing clone drain".into());
    };
    check(*clones.expr == parse_quote!(clone_requests.drain(..)), "wrong clone producer")?;
    let clone = append(&skills, 2279, &clones.body, 2280, 2284, Payload::Clone)?;
    let (retained, death) = retire(&combat, &mob)?;
    let expiry = projectile_expiry(&combat)?;
    let writers = storage(&data, "MobTable", MOBS, &world.site(441), 23)?;
    check(
        writers
            == BTreeSet::from([empty.as_str(), squad.as_str(), targeted.as_str(), clone.as_str(), retained.as_str()]),
        "MobTable writer set changed",
    )?;
    let shot_anchors = storage(&data, "ProjectileTable", SHOTS, &world.site(442), 14)?;
    check(shot_anchors.contains(expiry.as_str()), "missing expiry anchor")?;

    for (id, family, owner, line) in [
        ("mi", MOBS, "MobTable", 13),
        ("mv", MOBS, "MobTable", 16),
        ("mh", HP, "MobTable", 26),
        ("id", IDS, "World", 456),
        ("dspawn", DIRECTOR, "DirectorTable", 168),
        ("grid", GRID, "World.derived", 433),
        ("pr", SHOTS, "ProjectileTable", 91),
    ] {
        row(&data, "datasets", family)?;
        let t = row(&sys, "authority_resources", id)?;
        expect(t, "dataset", family)?;
        expect(t, "owner", owner)?;
        expect(t, "source", world.0)?;
        check(t.get("line").and_then(Item::as_integer) == Some(line), "authority resource moved")?;
    }

    // Three World acquisitions, never an in-place clear or 3,000 spawns.
    let fresh = scene.stmt(40, parse_quote!(let mut world=World::interactive();))?;
    let restart =
        scene.stmt(63, parse_quote!((*world,*presentation)=Self::new_world(settings,role,world.match_rules,model);))?;
    let seeded = ai.stmt(162, parse_quote!(let mut world=World::seeded(seed,true);))?;
    let acquire = ["P2.frame.open", "P2.frame.restart", "P2.ai.headless_init"];
    owners(&sys, &empty, &acquire)?;
    for (id, site) in acquire.into_iter().zip([fresh, restart, seeded]) {
        phase(&sys, id, &[&site, &empty], &["authority.mob.membership"], &[MOBS])?;
    }

    // Bind the twelve historical route joins to actual call statements,
    // without turning source links into inferred whole-program provenance.
    content.stmt(282, parse_quote!(spawn_squad_at_dist(world,tier,820.0);))?;
    content
        .stmt(289, parse_quote!(spawn_squad_around_bosses(world,tier,ring_radius,base_angle,std::f32::consts::TAU);))?;
    content
        .stmt(300, parse_quote!(spawn_squad_around_bosses(world,tier,820.0,center_angle,std::f32::consts::TAU/8.0);))?;
    content
        .stmt(311, parse_quote!(spawn_squad_arc_at(world,tier,target,ring_radius,center_angle,arc_width,living);))?;
    let counter = content.stmt(314, parse_quote!(*director.total_mobs_spawned+=count;))?;
    let commands = ["P7.command.squads", "P7.command.maxsquads"];
    let policies = ["P6.AI1.director_neural_apply", "P6.AI1.director_fallback_apply"];
    owners(&sys, &squad, &[commands[0], commands[1], policies[0], policies[1], "P1.dec.callback"])?;
    for (id, n) in commands.into_iter().zip([150, 183]) {
        let call = auth.stmt(n, parse_quote!(spawn_squad_perimeter(world,tier);))?;
        phase(
            &sys,
            id,
            &[&call, &squad, &counter],
            &["authority.mob.spawn", "authority.director.spawn_count"],
            &[MOBS, DIRECTOR],
        )?;
    }
    let neural = ai.stmt(350, parse_quote!(spawn_squad_in_sector(world,tier,decision.spawn_sector);))?;
    let fallback = ai.stmt(529, parse_quote!(spawn_squad_in_sector(world,tier as u8,sector);))?;
    let now = ["mi@now", "mv@now", "mh@now", "id@now", "dspawn@now"];
    for (id, call) in policies.into_iter().zip([neural, fallback]) {
        phase(
            &sys,
            id,
            &[&call, &squad, &counter],
            &["world.mobs.spawn", "world.director.spawn_count"],
            &[MOBS, DIRECTOR],
        )?;
        phase(&sys, "P1.dec.callback", &[&call, &squad], &now, &[MOBS, HP, IDS, DIRECTOR])?;
    }

    content.stmt(535, parse_quote!(spawn_single_mob_at_pos_with_elite(world,tier,pos,false);))?;
    content.stmt(540, parse_quote!(spawn_single_mob_at_pos_with_elite(world,tier,pos,true);))?;
    let count_one = content.stmt(529, parse_quote!(*director.total_mobs_spawned+=1;))?;
    owners(&sys, &targeted, &["P7.skills.structure_spawn", "P1.skills.structures"])?;
    for call in [
        skills.stmt(1859, parse_quote!(crate::content::mobs::spawn_elite_guard_at_pos(world,guard_tier,guard_pos);))?,
        skills.stmt(
            1913,
            parse_quote!(crate::content::mobs::spawn_single_mob_at_pos(world,candidate_tier,pos+offset);),
        )?,
        skills.stmt(
            1923,
            parse_quote!(crate::content::mobs::spawn_single_mob_at_pos(world,altar_tier,altar_pos+offset);),
        )?,
    ] {
        phase(
            &sys,
            "P7.skills.structure_spawn",
            &[&call, &targeted, &count_one],
            &["authority.mob.spawn", "authority.director.spawn_count"],
            &[MOBS, DIRECTOR],
        )?;
        phase(&sys, "P1.skills.structures", &[&call, &targeted], &now, &[MOBS, HP, IDS, DIRECTOR])?;
    }

    owners(&sys, &clone, &["P7.skills.hero_clone", "P1.skills.heroes"])?;
    phase(&sys, "P7.skills.hero_clone", &[&clone], &["authority.mob.spawn"], &[MOBS])?;
    phase(&sys, "P1.skills.heroes", &[&clone], &now[..4], &[MOBS, HP, IDS])?;
    let compact = ["P7.combat.mob_death", "P1.combat.mob_deaths"];
    owners(&sys, &death, &compact)?;
    owners(&sys, &retained, &compact)?;
    world_arg(&combat.signature(411)?, "update_combat_with_presentation")?;
    let step = combat.stmt(433, parse_quote!(collect_mob_deaths_and_drops(presentation,world,&mut scratch);))?;
    let repair = combat.site(1305);
    phase(
        &sys,
        compact[0],
        &[&death, &retained, &repair],
        &["authority.mob.membership", "authority.grid"],
        &[MOBS, GRID],
    )?;
    phase(
        &sys,
        compact[1],
        &[&step, &death, &retained, &repair],
        &["mi@after_combat", "mv@after_combat", "mh@after_combat", "id@after_combat", "grid@after_combat"],
        &[MOBS, HP, IDS, GRID],
    )?;

    // The P1 phase names the delegate, not the inner physical retention.
    let delegate = combat.stmt(431, parse_quote!(expire_projectiles(world,dt);))?;
    owners(&sys, &expiry, &["P7.combat.expiry"])?;
    phase(
        &sys,
        "P7.combat.expiry",
        &[&combat.site(1190), &combat.site(1191), &expiry],
        &["authority.proj.membership", "authority.proj.lifetime"],
        &[SHOTS],
    )?;
    phase(&sys, "P1.combat.expire", &[&delegate], &["pr@after_combat"], &[SHOTS])?;
    let extra = match mode {
        Mode::Common => "",
        Mode::Pools => {
            pool_membership(root, &world, &skills, &data, &sys)?;
            " AcidPoolTable: 1 append + 1 retain; BlackHoleTable: 1 retain + 1 push. \
             P7 Acid append: per push, read next_id into id, checked-increment, then write columns."
        }
        Mode::GemsStructures => {
            gem_structure_membership(root, [&world, &skills, &combat, &auth, &ai, &scene], &data, &sys)?;
            " GemTable + StructureTable: 5 + 5 operation locators and scoped registry roles only."
        }
        Mode::Projectiles => {
            projectile_additions(root, &skills, &combat, &step, &data, &sys, &shot_anchors)?;
            " ProjectileTable additions: 1 append + 3 push locators and scoped registry roles only."
        }
        Mode::RosterDirector => {
            roster_director(root, [&world, &auth, &ai], acquire, &data, &sys)?;
            " BossTable + DirectorTable: 5 + 3 membership links and 2 control links (pinned registry roles only)."
        }
    };
    println!(
        "Scoped MobTable: 3 appends + 1 retirement, 1 empty constructor, 12 registry routes; \
         ProjectileTable: 1 expiry.{extra} Other writes and aliases not assessed."
    );
    Ok(())
}
