//! S01.3: optional, read-only discovery of DIRECT operands in reviewed Rust slices.
//! From checkout: cargo run --locked --offline -j1 --manifest-path
//! tools/architecture/audit/Cargo.toml --example world_access -- .
//! Exit 2 = discovery only (never a complete access proof), 1 = rejected input.
//!
//! Add reviewed function rows to world_access.json, with links=[] for discovery.
//! An offset and its first line are reviewed together; bytes outside the slice
//! are not read, so global line numbering / enclosing module are NOT re-proved.
//! Ordinary &mut World syntax, not rustc name resolution, alias analysis,
//! callee semantics or cfg activation. RMW = compound-assignment syntax;
//! not proof of a physical store. Operand order is textual, not runtime.

#![forbid(unsafe_code)]
#![cfg(not(test))]

#[allow(dead_code)]
#[path = "../src/fence.rs"]
mod fence;
use fence::{Res, arr, canonical_json, hash, keys, limited, local_root, pass, rel, st, u};
use quote::ToTokens;
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    env, fs,
    io::{Read, Seek, SeekFrom},
    path::Path,
    process::ExitCode,
};
use syn::{
    BinOp, Expr, FnArg, ItemFn, Member, Pat, ext::IdentExt, parse::Parser, parse_quote,
    spanned::Spanned, visit::{self, Visit},
};
use toml_edit::{DocumentMut, Item, Table};

// Only the compiled-in manifest selects source files. Never decode an entire
// mixed source container, nor grant reads based on an untrusted registry.
fn slice(root: &Path, cap: &Value) -> Res<String> {
    keys(cap, &["path", "offset", "size", "length", "line", "sha256"])?;
    let path = st(&cap["path"])?;
    rel(path)?;
    pass(path.starts_with("src/ecs/") && path.ends_with(".rs"), "source-path")?;
    let (parent, file) = path.rsplit_once('/').ok_or("source-path")?;
    let p = local_root(&parent.split('/').fold(root.to_owned(), |p, n| p.join(n)))?.join(file);
    let m = fs::symlink_metadata(&p).map_err(|_| "source-missing")?;
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        pass(m.file_attributes() & 0x400 == 0, "source-reparse")?;
    }
    pass(m.is_file() && p.canonicalize().ok().as_ref() == Some(&p), "source-alias")?;
    let (start, n, size) = (u(&cap["offset"])?, u(&cap["length"])?, u(&cap["size"])?);
    pass((1..=65536).contains(&n) && n <= size && start <= size - n, "source-range")?;
    pass((1..=1_000_000).contains(&u(&cap["line"])?), "line-origin")?;
    let mut f = fs::File::open(p).map_err(|_| "source-open")?;
    pass(f.metadata().map_err(|_| "source-meta")?.len() == size as u64, "source-size")?;
    f.seek(SeekFrom::Start(start as u64)).map_err(|_| "source-seek")?;
    let mut b = vec![0; n];
    f.read_exact(&mut b).map_err(|_| "source-read")?;
    pass(hash(&b) == st(&cap["sha256"])? && b.ends_with(b"\n"), "source-drift")?;
    String::from_utf8(b).map_err(|_| "source-encoding")
}

type Address = (usize, usize, String); // file line, zero-based column, field
#[derive(Default)]
struct Scan {
    base: usize,
    uses: BTreeMap<Address, String>,
    open: BTreeSet<Address>,
    reject: bool,
}

impl Scan {
    fn at(&self, x: &impl Spanned, label: &str) -> Address {
        let p = x.span().start();
        (self.base + p.line, p.column, label.to_owned())
    }
    fn pending(&mut self, x: &impl Spanned, why: &str) {
        let address = self.at(x, why);
        self.open.insert(address);
    }
    // The direct parent's context wins; an unclassified place (e.g. a
    // nested projection, index, dereference or argument) is NOT a value read.
    fn operand(&mut self, x: &Expr, role: &str) -> bool {
        let Expr::Field(f) = x else { return false };
        let (Expr::Path(w), Member::Named(name)) = (&*f.base, &f.member) else { return false };
        if !w.path.is_ident("world") || w.qself.is_some() || !w.attrs.is_empty() || !f.attrs.is_empty() {
            return false;
        }
        let address = self.at(x, &name.unraw().to_string());
        self.uses.entry(address).or_insert_with(|| role.to_owned());
        true
    }
}

impl<'ast> Visit<'ast> for Scan {
    fn visit_expr(&mut self, e: &'ast Expr) {
        match e {
            Expr::Assign(a) => {
                self.operand(&a.left, "write");
                self.operand(&a.right, "read");
            }
            Expr::Binary(b) => {
                use BinOp::*;
                match b.op {
                    AddAssign(_) | SubAssign(_) | MulAssign(_) | DivAssign(_) | RemAssign(_)
                    | BitXorAssign(_) | BitAndAssign(_) | BitOrAssign(_) | ShlAssign(_) | ShrAssign(_) => {
                        let op = format!("rmw:{}", b.op.to_token_stream());
                        self.operand(&b.left, &op);
                    }
                    Add(_) | Sub(_) | Mul(_) | Div(_) | Rem(_) | And(_) | Or(_) | BitXor(_)
                    | BitAnd(_) | BitOr(_) | Shl(_) | Shr(_) | Eq(_) | Lt(_) | Le(_) | Ne(_) | Ge(_) | Gt(_) => {
                        self.operand(&b.left, "read");
                    }
                    _ => self.reject = true,
                }
                self.operand(&b.right, "read");
            }
            Expr::Reference(r) => {
                self.operand(&r.expr, if r.mutability.is_some() { "borrow-mut" } else { "borrow" });
            }
            Expr::MethodCall(c) => {
                let method = format!("receiver:{}", c.method);
                self.operand(&c.receiver, &method);
                self.pending(e, &method);
            }
            Expr::Call(_) => self.pending(e, "callee"),
            Expr::Path(p) if p.path.get_ident().is_some_and(|id| id.unraw() == "world") => {
                self.pending(e, "bare-world");
            }
            Expr::Closure(_) | Expr::Async(_) | Expr::Const(_) | Expr::Unsafe(_) => {
                self.pending(e, "nested-scope");
                return;
            }
            Expr::Field(_) if self.operand(e, "unknown-place") => return,
            Expr::Verbatim(_) => self.reject = true,
            _ => {}
        }
        visit::visit_expr(self, e);
    }
    fn visit_local(&mut self, l: &'ast syn::Local) {
        if !l.attrs.is_empty() && l.attrs.iter().all(|a| a.path().is_ident("cfg")) {
            self.pending(l, "cfg-local");
            self.visit_pat(&l.pat);
            return;
        }
        if let (Pat::Ident(p), Some(i)) = (&l.pat, &l.init) {
            if p.by_ref.is_none() && p.subpat.is_none() {
                self.operand(&i.expr, "read");
            }
        }
        visit::visit_local(self, l);
    }
    fn visit_pat_ident(&mut self, p: &'ast syn::PatIdent) {
        self.reject |= p.ident.unraw() == "world";
        visit::visit_pat_ident(self, p);
    }
    fn visit_item(&mut self, _: &'ast syn::Item) { self.reject = true; }
    fn visit_macro(&mut self, _: &'ast syn::Macro) { self.reject = true; }
    fn visit_attribute(&mut self, _: &'ast syn::Attribute) { self.reject = true; }
}

fn row<'a>(doc: &'a DocumentMut, group: &str, key: &str, expected: &str) -> Res<&'a Table> {
    let rows = doc.get(group).and_then(Item::as_array_of_tables).ok_or("registry-table")?;
    let mut matches = rows.iter().filter(|t| t.get(key).and_then(Item::as_str) == Some(expected));
    let one = matches.next().ok_or("missing-row")?;
    pass(matches.next().is_none(), "duplicate-row")?;
    Ok(one)
}
fn has(t: &Table, key: &str, expected: &str) -> Res<()> {
    let a = t.get(key).and_then(Item::as_array).ok_or("registry-array")?;
    pass(a.iter().filter(|v| v.as_str() == Some(expected)).count() == 1, "registry-edge")
}

struct Registry {
    data: DocumentMut,
    systems: DocumentMut,
    fields: BTreeMap<String, String>,
}
impl Registry {
    // For open operands show all candidate phases or an empty list; don't
    // silently substitute a later phase referring back to the same line.
    fn candidates(&self, file: &str, scan: &Scan) -> Res<Value> {
        let rows = self.systems.get("systems").and_then(Item::as_array_of_tables).ok_or("registry")?;
        let mut at = BTreeMap::new();
        for (line, _, _) in scan.uses.keys() {
            let key = format!("{file}:{line}");
            let matches: Vec<_> = rows.iter().filter(|r| {
                r.get("source_refs").and_then(Item::as_array)
                    .is_some_and(|a| a.iter().any(|v| v.as_str() == Some(key.as_str())))
            }).filter_map(|r| r.get("id").and_then(Item::as_str)).collect();
            at.insert(key, matches);
        }
        Ok(json!(at))
    }
    fn link(&self, scan: &Scan, file: &str, b: &Value) -> Res<Value> {
        keys(b, &["phase","cfg","field","mode","lines","owner","read","write","references"])?;
        let (id, owner) = (st(&b["phase"])?, st(&b["owner"])?);
        let (field, mode) = (st(&b["field"])?, st(&b["mode"])?);
        let t = row(&self.systems, "systems", "id", id)?;
        let (checkpoint, _) = id.split_once('.').ok_or("phase")?;
        pass(t.get("checkpoint").and_then(Item::as_str) == Some(checkpoint)
            && t.get("cfg").and_then(Item::as_str) == Some(st(&b["cfg"])?), "phase-cfg")?;
        row(&self.data, "datasets", "id", owner)?;
        has(t, "resources", owner)?;
        has(row(&self.systems, "dataset_system_join", "dataset", owner)?, "systems", id)?;

        let references = arr(&b["references"])?;
        for r in references { has(t, "source_refs", st(r)?)?; }
        let (read, write) = (st(&b["read"])?, st(&b["write"])?);
        let class = if mode.starts_with("receiver:") {
            // A previously reviewed call anchor, NOT a direct field value
            // read or a conclusion about a method's effects from its name.
            pass(!references.is_empty() && !read.is_empty() && write.is_empty(), "call-reference")?;
            "external-reference-only"
        } else {
            has(t, "source_refs", self.fields.get(field).ok_or("missing-field-declaration")?)?;
            pass(matches!(mode, "read" | "write") || mode.starts_with("rmw:"), "not-direct")?;
            pass((mode == "write") == read.is_empty() && (mode == "read") == write.is_empty(),
                "read-write-mode")?;
            "direct-operand"
        };
        if !read.is_empty() { has(t, "reads", read)?; }
        if !write.is_empty() { has(t, "writes", write)?; }
        let mut lines = BTreeSet::new();
        for value in arr(&b["lines"])? {
            let line = u(value)?;
            let count = scan.uses.iter().filter(|((l, _, f), op)| {
                *l == line && f.as_str() == field && op.as_str() == mode
            }).count();
            pass(count == 1 && lines.insert(line), "ambiguous-or-absent-operand")?;
            has(t, "source_refs", &format!("{file}:{line}"))?;
        }
        pass(!lines.is_empty(), "empty-link")?;
        Ok(json!({"kind":class, "edge":b}))
    }
}

fn run(root: &Path) -> Res<Value> {
    let raw = include_str!("world_access.json").replace("\r\n", "\n");
    let plan = canonical_json(raw.as_bytes(), "manifest")?;
    keys(&plan, &["declarations","functions"])?;
    let registry = |p: &str| -> Res<DocumentMut> {
        let bytes = limited(root, p, 2_000_000)?;
        std::str::from_utf8(&bytes).map_err(|_| "registry-utf8")?
            .parse::<DocumentMut>().map_err(|_| "registry-toml")
    };
    let mut reg = Registry {
        data: registry("docs/architecture/data.toml")?,
        systems: registry("docs/architecture/systems.toml")?,
        fields: BTreeMap::new(),
    };
    for d in arr(&plan["declarations"])? {
        keys(d, &["cap","field","type"])?;
        let cap = &d["cap"];
        let s = slice(root, cap)?;
        let f = syn::Field::parse_named.parse_str(s.trim().strip_suffix(',').ok_or("field-comma")?)
            .map_err(|_| "field-parse")?;
        let field = st(&d["field"])?;
        pass(st(&cap["path"])? == "src/ecs/world.rs" && f.attrs.is_empty()
            && f.ident.is_some_and(|id| id == field)
            && f.ty.to_token_stream().to_string() == st(&d["type"])?, "field-type")?;
        let anchor = format!("src/ecs/world.rs:{}", u(&cap["line"])?);
        pass(reg.fields.insert(field.to_owned(), anchor).is_none(), "duplicate-field")?;
    }
    let mut rows = Vec::new();
    let mut seen = BTreeSet::new();
    for r in arr(&plan["functions"])? {
        keys(r, &["cap","function","prefix","links"])?;
        let cap = &r["cap"];
        let (file, name) = (st(&cap["path"])?, st(&r["function"])?);
        pass(seen.insert((file,name)), "duplicate-function")?;
        let mut src = slice(root, cap)?;
        let prefix = r["prefix"].as_bool().ok_or("prefix")?;
        if prefix { src.push_str("}\n"); }
        let f: ItemFn = syn::parse_str(&src).map_err(|_| "function-parse")?;
        let world: FnArg = parse_quote!(world: &mut World);
        pass(f.sig.ident == name && f.attrs.is_empty() && f.sig.generics.params.is_empty()
            && f.sig.inputs.iter().filter(|a| **a == world).count() == 1, "function-receiver")?;
        let mut scan = Scan { base: u(&cap["line"])? - 1, ..Scan::default() };
        scan.visit_block(&f.block);
        pass(!scan.reject, "shadow-macro-item-or-attribute")?;
        let links = arr(&r["links"])?.iter().map(|b| reg.link(&scan, file, b)).collect::<Res<Vec<_>>>()?;
        let sites: Vec<_> = scan.uses.iter().map(|((l,c,f),m)| (l,c,f,m)).collect();
        let candidates = reg.candidates(file, &scan)?;
        rows.push(json!({"file":file, "function":name, "prefix":prefix, "sites":sites,
            "links":links, "source_phases_only":candidates, "unresolved":scan.open}));
    }
    pass(!rows.is_empty(), "no-functions")?;
    Ok(json!({"status":"discovery-only", "complete":false, "functions":rows,
        "site_columns":["line","column0","field","operand"],
        "unknown":"All unlinked sites, borrows, indirect paths, callees, aliases and omitted bodies remain open."}))
}

fn main() -> ExitCode {
    let args: Vec<_> = env::args_os().skip(1).collect();
    let [root] = args.as_slice() else {
        eprintln!("usage: world_access CHECKOUT");
        return ExitCode::FAILURE;
    };
    match local_root(Path::new(root)).and_then(|p| run(&p)) {
        Ok(report) => { println!("{report}"); ExitCode::from(2) }
        Err(e) => { eprintln!("world_access: {e}"); ExitCode::FAILURE }
    }
}
