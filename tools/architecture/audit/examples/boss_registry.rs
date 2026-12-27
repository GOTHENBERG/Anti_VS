//! Local registry half of the opt-in BossTable check. Run at the checkout root:
//! cargo run --manifest-path tools/architecture/audit/Cargo.toml --locked --offline -j1 --example boss_registry -- .
//! Add --packed after the checkout path for all seven packed_table! declarations.
//! Or --mob for World.mobs: the two columns! groups forming MobTable.
//! Pair with: cargo check --manifest-path sim/Cargo.toml --lib --features architecture-audit --locked --offline -j1
//! Use an external CARGO_TARGET_DIR. Neither command runs the game.
//!
//! This checks the registry against the checked compiler witness, not the live
//! table against the witness. The sim check does the latter, including roles.
//! No release/pack authority or whole-project claim is produced.

use quote::ToTokens;
use sha2::{Digest, Sha256};
use std::{env, error::Error, fs, path::Path, process::ExitCode};
use syn::{parse::{Parse, ParseStream}, Expr, Field, Ident, Item, Lit, Pat, Stmt, Token, Type};
use toml_edit::{DocumentMut, Item as Toml};

type Result<T> = std::result::Result<T, Box<dyn Error>>;
const STORAGE: &str = "storage.BossTable";
// Re-pin only after reviewing and compiling a changed Rust witness. The
// historical whole-registry checksum in its doc comment is NOT a freshness test.
const WITNESS: &str = "002de29b0684615b4e8e8d55df4a431752a502c7c394b1aa87bf3f89018466c0";

const PACKED_WITNESS: &str = "2af6759bace4a8c322c1a69cc53e04a2edee1d7205a43f94654853a6ad69ed63";
const MOB_WITNESS: &str = "b0d5cd56825fa16136e9a2033e88bd9c52e93783f52fd498d6fb375e46c105c4";

fn string_literal(expr: &Expr) -> Result<String> {
    if let Expr::Lit(lit) = expr {
        if let Lit::Str(s) = &lit.lit {
            return Ok(s.value());
        }
    }
    Err("expected a literal name or type in the BossTable witness".into())
}

// Use the literal array rustc checks. Never recover it from comments, regexes,
// the registry's own digest, or a second manually transcribed list of fields.
fn witness(src: &str) -> Result<Vec<(String, String)>> {
    let sha: String = Sha256::digest(src.as_bytes())
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    if sha != WITNESS {
        return Err(format!("unreviewed boss_schema_audit.rs: expected {WITNESS}, got {sha}").into());
    }
    let ast = syn::parse_file(src)?;
    for item in &ast.items {
        let Item::Const(c) = item else { continue };
        let Expr::Block(body) = c.expr.as_ref() else { continue };
        for stmt in &body.block.stmts {
            let Stmt::Local(local) = stmt else { continue };
            let Pat::Ident(binding) = &local.pat else { continue };
            if binding.ident != "expected" {
                continue;
            }
            let init = local.init.as_ref().ok_or("missing witness initializer")?;
            let Expr::Array(cols) = init.expr.as_ref() else {
                return Err("expected BossTable literal array".into());
            };
            if cols.elems.len() != 38 {
                return Err("expected the reviewed 38-column witness".into());
            }
            let mut out = Vec::with_capacity(cols.elems.len());
            for row in &cols.elems {
                let Expr::Tuple(t) = row else { return Err("expected witness tuple".into()) };
                if t.elems.len() != 3 {
                    return Err("expected (field, type, role)".into());
                }
                out.push((string_literal(&t.elems[0])?, string_literal(&t.elems[1])?));
            }
            return Ok(out);
        }
    }
    Err("missing checked BossTable witness".into())
}

fn check_storage(doc: &DocumentMut, table: &str, expected: &[(String, String)]) -> Result<()> {
    let storage = format!("storage.{table}");
    let mut rows = doc
        .get("physical_storage")
        .and_then(Toml::as_array_of_tables)
        .ok_or("missing [[physical_storage]]")?
        .iter()
        .filter(|t| {
            t.get("id").and_then(Toml::as_str) == Some(storage.as_str())
                || t.get("storage_type").and_then(Toml::as_str) == Some(table)
        });
    let row = rows.next().ok_or_else(|| format!("missing {storage}"))?;
    if rows.next().is_some()
        || row.get("id").and_then(Toml::as_str) != Some(storage.as_str())
        || row.get("storage_type").and_then(Toml::as_str) != Some(table)
    {
        return Err(format!("duplicate or mistyped {storage}").into());
    }
    let declared = row
        .get("physical_columns")
        .and_then(Toml::as_integer)
        .ok_or_else(|| format!("missing or non-integer {storage}.physical_columns"))?;
    let cols = row
        .get("column_root_types")
        .and_then(Toml::as_array)
        .ok_or_else(|| format!("missing {storage}.column_root_types array"))?;
    if declared != expected.len() as i64 || cols.len() != expected.len() {
        return Err(format!(
            "{storage}: expected {} columns, declared {declared}, found {}",
            expected.len(), cols.len()
        ).into());
    }
    for (i, ((name, ty), value)) in expected.iter().zip(cols.iter()).enumerate() {
        let key = format!("{storage}.column_root_types[{i}]");
        let raw = value.as_str().ok_or_else(|| format!("{key}: expected a string for {name}"))?;
        let mismatch = || format!("{key}: Rust witness expects {name}: {ty}; data.toml has {raw:?}");
        let (found, actual) = raw.split_once(':').ok_or_else(&mismatch)?;
        // Parse Rust types, not whitespace-stripped strings: nested generics,
        // tuples and qualified paths allow spacing, but aliases don't collapse.
        if found.trim() != name.as_str()
            || syn::parse_str::<Type>(actual).map_err(|_| mismatch())? != syn::parse_str::<Type>(ty)?
        {
            return Err(mismatch().into());
        }
    }
    Ok(())
}

// Read the exact declaration arguments used by rustc. Roles are enforced by
// the sim const and typed checks; the registry lists only ordered column roots.
type Fields = Vec<(String, String)>;

struct Packed {
    table: String,
    columns: Fields,
    resources: Fields,
}

fn group(input: ParseStream<'_>, label: &str) -> syn::Result<Fields> {
    if input.parse::<Ident>()? != label {
        return Err(input.error("unexpected packed_contract! group"));
    }
    let content;
    syn::braced!(content in input);
    let fields = content.parse_terminated(Field::parse_named, Token![,])?;
    let mut out = Vec::with_capacity(fields.len());
    for field in fields {
        let name = field.ident.ok_or_else(|| content.error("expected a named field"))?;
        out.push((name.to_string(), field.ty.to_token_stream().to_string()));
    }
    Ok(out)
}

impl Parse for Packed {
    fn parse(input: ParseStream<'_>) -> syn::Result<Self> {
        input.parse::<Ident>()?; // paired module / World field
        input.parse::<Token![:]>()?;
        let table = input.parse::<Ident>()?.to_string();
        for _ in 0..4 { // entity, read view, edit view, iterator
            input.parse::<Token![,]>()?;
            input.parse::<Ident>()?;
        }
        input.parse::<Token![;]>()?;
        let mut columns = group(input, "copy")?;
        columns.extend(group(input, "borrow")?);
        let resources = group(input, "resource")?;
        Ok(Self { table, columns, resources })
    }
}

fn check_acid_singleton(doc: &DocumentMut, field: &str, ty: &str) -> Result<()> {
    let path = format!("AcidPoolTable.{field}");
    let mut owners = doc.get("datasets").and_then(Toml::as_array_of_tables)
        .ok_or("missing [[datasets]]")?.iter()
        .filter(|d| d.get("id").and_then(Toml::as_str) == Some("kernel.pools-and-holes"));
    let owner = owners.next().ok_or("missing kernel.pools-and-holes")?;
    if owners.next().is_some() {
        return Err("duplicate kernel.pools-and-holes".into());
    }
    let mut hints = owner.get("typed_member_hints").and_then(Toml::as_array)
        .ok_or("missing kernel.pools-and-holes.typed_member_hints")?.iter()
        .filter_map(|v| v.as_inline_table())
        .filter(|h| h.get("path").and_then(|v| v.as_str()) == Some(path.as_str()));
    let actual = hints.next().and_then(|h| h.get("rust_type")).and_then(|v| v.as_str())
        .ok_or_else(|| format!("missing singleton type for {path}"))?;
    if hints.next().is_some() {
        return Err(format!("duplicate registry hint for {path}").into());
    }
    if syn::parse_str::<Type>(actual).ok() != Some(syn::parse_str::<Type>(ty)?) {
        return Err(format!("{path}: Rust expects {ty}, data.toml has {actual:?}").into());
    }
    Ok(())
}

fn check_family(repo: &Path, doc: &DocumentMut) -> Result<()> {
    let src = fs::read_to_string(repo.join("src/ecs/packed_schema_audit.rs"))?;
    let digest: String = Sha256::digest(src.as_bytes()).iter().map(|b| format!("{b:02x}")).collect();
    if digest != PACKED_WITNESS {
        return Err(format!("unreviewed packed_schema_audit.rs: {digest}").into());
    }
    let mut seen = std::collections::BTreeSet::new();
    let mut columns = 0;
    for item in syn::parse_file(&src)?.items {
        let Item::Macro(m) = item else { continue };
        if !m.mac.path.is_ident("packed_contract") {
            continue;
        }
        let row: Packed = m.mac.parse_body()?;
        if !seen.insert(row.table.clone()) {
            return Err(format!("duplicate witness for {}", row.table).into());
        }
        check_storage(doc, &row.table, &row.columns)?;
        columns += row.columns.len();
        match (row.table.as_str(), row.resources.as_slice()) {
            ("AcidPoolTable", [(name, ty)]) if name == "next_id" => {
                check_acid_singleton(doc, name, ty)?;
            }
            ("AcidPoolTable", _) => return Err("missing or changed AcidPoolTable resource".into()),
            (_, []) => {},
            _ => return Err(format!("unexpected resource for {}", row.table).into()),
        }
    }
    if seen.len() != 6 || columns != 68 || !seen.contains("AcidPoolTable") {
        return Err("expected the 6 additional packed tables (68 columns)".into());
    }
    Ok(())
}

// MobTable uses columns! twice. Keep the storage split separate from the
// packed_table! contract; neither the entity nor its views has this order.
struct Mob(Fields);

impl Parse for Mob {
    fn parse(input: ParseStream<'_>) -> syn::Result<Self> {
        let mut columns = Vec::with_capacity(23);
        for (slot, table, count) in [
            ("visible", "VisibleMobs", 12),
            ("simulation", "SimulationColumns", 11),
        ] {
            if input.parse::<Ident>()? != slot {
                return Err(input.error("unexpected MobTable group order"));
            }
            input.parse::<Token![:]>()?;
            let fields = group(input, table)?;
            if fields.len() != count {
                return Err(input.error("unexpected MobTable group size"));
            }
            columns.extend(fields);
        }
        Ok(Self(columns))
    }
}

fn check_mob(repo: &Path) -> Result<()> {
    let src = fs::read_to_string(repo.join("src/ecs/mob_schema_audit.rs"))?;
    let digest: String = Sha256::digest(src.as_bytes()).iter().map(|b| format!("{b:02x}")).collect();
    if digest != MOB_WITNESS {
        return Err(format!("unreviewed mob_schema_audit.rs: {digest}").into());
    }
    let ast = syn::parse_file(&src)?;
    let mut contracts = ast.items.iter().filter_map(|item| match item {
        Item::Macro(m) if m.mac.path.is_ident("mob_contract") => Some(&m.mac),
        _ => None,
    });
    let contract = contracts.next().ok_or("missing mob_contract! declaration")?;
    if contracts.next().is_some() {
        return Err("duplicate mob_contract! declaration".into());
    }
    let mob: Mob = contract.parse_body()?;
    let data = fs::read_to_string(repo.join("docs/architecture/data.toml"))?;
    let doc = data.parse::<DocumentMut>().map_err(|_| "invalid architecture data.toml")?;
    check_storage(&doc, "MobTable", &mob.0)?;
    println!("columns!: MobTable, 23 ordered registry names/types match (12 visible + 11 simulation)");
    Ok(())
}

fn check(repo: &Path, packed: bool) -> Result<()> {
    let source = fs::read_to_string(repo.join("src/ecs/boss_schema_audit.rs"))?;
    let expected = witness(&source)?;
    let data = fs::read_to_string(repo.join("docs/architecture/data.toml"))?;
    let doc = data.parse::<DocumentMut>().map_err(|_| "invalid architecture data.toml")?;
    check_storage(&doc, "BossTable", &expected)?;
    if packed {
        check_family(repo, &doc)?;
        println!(
            "packed_table!: 7 tables, 106 ordered registry names/types match; AcidPoolTable.next_id: usize separately"
        );
    } else {
        println!(
            "{STORAGE}: {} ordered registry names/types match the Rust witness",
            expected.len()
        );
    }
    Ok(())
}

fn main() -> ExitCode {
    let args: Vec<_> = env::args_os().skip(1).collect();
    let (scope, result) = match args.as_slice() {
        [repo] => ("BossTable", check(Path::new(repo), false)),
        [repo, flag] if flag.as_os_str() == std::ffi::OsStr::new("--packed") => {
            ("packed_table!", check(Path::new(repo), true))
        }
        [repo, flag] if flag.as_os_str() == std::ffi::OsStr::new("--mob") => {
            ("MobTable", check_mob(Path::new(repo)))
        }
        _ => {
            eprintln!("usage: boss_registry <checkout-root> [--packed|--mob]");
            return ExitCode::FAILURE;
        }
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("{scope} registry check failed: {e}");
            ExitCode::FAILURE
        }
    }
}
