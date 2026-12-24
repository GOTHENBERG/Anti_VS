//! Inventory declarations, not just container names in source text.
//! Each identity includes the module file, lexical owner, field and span.
//! This scanner never infers a Rust DefId or a write from an AST spelling.
#![forbid(unsafe_code)]
use quote::ToTokens;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeMap,
    env, fs,
    path::{Component, Path, PathBuf},
};
use syn::{
    spanned::Spanned,
    visit::{self, Visit},
    *,
};

fn tokens(x: &impl ToTokens) -> String {
    x.to_token_stream().to_string()
}

#[derive(Default)]
struct Shape {
    paths: Vec<String>,
    markers: Vec<&'static str>,
}

impl<'a> Visit<'a> for Shape {
    fn visit_type_path(&mut self, t: &'a TypePath) {
        self.paths.push(
            t.path
                .segments
                .iter()
                .map(|s| s.ident.to_string())
                .collect::<Vec<_>>()
                .join("::"),
        );
        visit::visit_type_path(self, t);
    }
    fn visit_type_array(&mut self, a: &'a TypeArray) {
        self.markers.push("array");
        // Length expressions (including const functions) aren't element types.
        self.visit_type(&a.elem);
    }
    fn visit_type_slice(&mut self, a: &'a TypeSlice) {
        self.markers.push("slice");
        self.visit_type(&a.elem);
    }
    fn visit_type_reference(&mut self, r: &'a TypeReference) {
        self.markers.push("ref");
        self.visit_type(&r.elem);
    }
    fn visit_type_bare_fn(&mut self, _: &'a TypeBareFn) {
        self.markers.push("signature");
    }
    fn visit_type_macro(&mut self, _: &'a TypeMacro) {
        self.markers.push("type-macro");
    }
}

#[derive(Default)]
struct Facts {
    scope: Vec<String>,
    declarations: Vec<Value>,
    imports: Vec<Value>,
    guards: Vec<String>,
}

fn guard(attrs: &[Attribute]) -> Vec<String> {
    attrs
        .iter()
        .filter(|a| {
            a.path().is_ident("cfg") || a.path().is_ident("cfg_attr") || a.path().is_ident("test")
        })
        .map(|a| tokens(&a.meta))
        .collect()
}

impl Facts {
    fn row(
        &mut self,
        kind: &str,
        name: &str,
        at: proc_macro2::Span,
        ty: Option<&Type>,
        hint: &str,
        attrs: &[Attribute],
    ) {
        let mut shape = Shape::default();
        if let Some(ty) = ty {
            shape.visit_type(ty);
        }
        let pos = at.start();
        let mut conditions = self.guards.clone();
        conditions.extend(guard(attrs));
        self.declarations.push(json!({
            "line": pos.line, "column": pos.column+1,
            "owner": self.scope.join("::"), "kind": kind, "name": name,
            "type": ty.map(tokens).unwrap_or_default(), "paths": shape.paths,
            "markers": shape.markers, "hint": hint, "guards": conditions
        }));
    }
    fn fields(&mut self, fields: &Fields, kind: &str) {
        for (i, f) in fields.iter().enumerate() {
            let name = f
                .ident
                .as_ref()
                .map(ToString::to_string)
                .unwrap_or_else(|| i.to_string());
            let at = f
                .ident
                .as_ref()
                .map(|n| n.span())
                .unwrap_or_else(|| f.ty.span());
            self.row(kind, &name, at, Some(&f.ty), "", &f.attrs);
            // The older source ledger includes leading attributes in spans.
            self.declarations.last_mut().unwrap()["begin"] = json!(f.span().start().line);
        }
    }
    fn within(&mut self, name: String, attrs: &[Attribute], f: impl FnOnce(&mut Self)) {
        let n = self.guards.len();
        self.guards.extend(guard(attrs));
        self.scope.push(name);
        f(self);
        self.scope.pop();
        self.guards.truncate(n);
    }
}

// These are syntax candidates only. In particular collect() is not necessarily a Vec.
fn candidate(x: &Expr) -> Option<&'static str> {
    match x {
        Expr::Array(_) | Expr::Repeat(_) => Some("array-init"),
        Expr::Macro(m) if m.mac.path.segments.last().is_some_and(|s| s.ident == "vec") => {
            Some("vec-init")
        }
        Expr::Macro(_) => Some("macro-init"),
        Expr::Call(c) => {
            let Expr::Path(p) = &*c.func else { return None };
            let mut parts = p.path.segments.iter().rev();
            if parts.next()?.ident == "from_fn" {
                return Some("array-candidate");
            }
            match parts.next()?.ident.to_string().as_str() {
                "Vec" | "VecDeque" | "BinaryHeap" | "SmallVec" | "HashMap" | "HashSet"
                | "BTreeMap" | "BTreeSet" | "LinkedList" | "IndexMap" | "IndexSet" => {
                    Some("collection-call")
                }
                _ => None,
            }
        }
        Expr::MethodCall(m) if m.method == "collect" || m.method == "to_vec" => Some("materialize"),
        Expr::MethodCall(m) if m.method == "clone" || m.method == "to_owned" => {
            Some("copy-candidate")
        }
        Expr::Paren(p) => candidate(&p.expr),
        Expr::Try(p) => candidate(&p.expr),
        Expr::Reference(p) => candidate(&p.expr),
        _ => None,
    }
}

impl<'a> Visit<'a> for Facts {
    fn visit_item_mod(&mut self, i: &'a ItemMod) {
        self.within(i.ident.to_string(), &i.attrs, |s| {
            visit::visit_item_mod(s, i)
        });
    }
    fn visit_item_fn(&mut self, i: &'a ItemFn) {
        self.within(i.sig.ident.to_string(), &i.attrs, |s| {
            visit::visit_item_fn(s, i)
        });
    }
    fn visit_item_impl(&mut self, i: &'a ItemImpl) {
        self.within(tokens(&i.self_ty), &i.attrs, |s| {
            visit::visit_item_impl(s, i)
        });
    }
    fn visit_impl_item_fn(&mut self, i: &'a ImplItemFn) {
        self.within(i.sig.ident.to_string(), &i.attrs, |s| {
            visit::visit_impl_item_fn(s, i)
        });
    }
    fn visit_item_struct(&mut self, i: &'a ItemStruct) {
        self.within(i.ident.to_string(), &i.attrs, |s| {
            s.fields(&i.fields, "field")
        });
    }
    fn visit_item_enum(&mut self, i: &'a ItemEnum) {
        self.within(i.ident.to_string(), &i.attrs, |s| {
            for v in &i.variants {
                if matches!(v.fields, Fields::Unit) {
                    s.row("tag", &v.ident.to_string(), v.span(), None, "", &v.attrs);
                }
                s.within(v.ident.to_string(), &v.attrs, |s| {
                    s.fields(&v.fields, "payload")
                });
            }
        });
    }
    fn visit_item_union(&mut self, i: &'a ItemUnion) {
        self.within(i.ident.to_string(), &i.attrs, |s| {
            for f in &i.fields.named {
                s.row(
                    "union",
                    &f.ident.as_ref().unwrap().to_string(),
                    f.span(),
                    Some(&f.ty),
                    "",
                    &f.attrs,
                );
            }
        });
    }
    fn visit_item_type(&mut self, i: &'a ItemType) {
        self.row(
            "alias",
            &i.ident.to_string(),
            i.ident.span(),
            Some(&i.ty),
            "",
            &i.attrs,
        );
    }
    fn visit_impl_item_type(&mut self, i: &'a ImplItemType) {
        self.row(
            "associated",
            &i.ident.to_string(),
            i.ident.span(),
            Some(&i.ty),
            "",
            &i.attrs,
        );
    }
    fn visit_item_const(&mut self, i: &'a ItemConst) {
        self.row(
            "const",
            &i.ident.to_string(),
            i.ident.span(),
            Some(&i.ty),
            "",
            &i.attrs,
        );
        visit::visit_item_const(self, i);
    }
    fn visit_impl_item_const(&mut self, i: &'a ImplItemConst) {
        self.row(
            "impl-const",
            &i.ident.to_string(),
            i.ident.span(),
            Some(&i.ty),
            "",
            &i.attrs,
        );
        visit::visit_impl_item_const(self, i);
    }
    fn visit_item_static(&mut self, i: &'a ItemStatic) {
        self.row(
            "static",
            &i.ident.to_string(),
            i.ident.span(),
            Some(&i.ty),
            "",
            &i.attrs,
        );
        visit::visit_item_static(self, i);
    }
    fn visit_item_use(&mut self, i: &'a ItemUse) {
        self.imports.push(json!([
            self.scope.join("::"),
            tokens(&i.tree),
            guard(&i.attrs)
        ]));
    }
    fn visit_local(&mut self, i: &'a Local) {
        let (name, ty) = match &i.pat {
            Pat::Type(t) => (&*t.pat, Some(&*t.ty)),
            other => (other, None),
        };
        let hint = i.init.as_ref().and_then(|v| candidate(&v.expr));
        if ty.is_some() || hint.is_some() {
            let binding = match name {
                Pat::Ident(p) => p.ident.to_string(),
                _ => "<pattern>".into(),
            };
            self.row(
                "local",
                &binding,
                i.span(),
                ty,
                hint.unwrap_or(""),
                &i.attrs,
            );
        }
        visit::visit_local(self, i);
    }
    fn visit_item_macro(&mut self, i: &'a ItemMacro) {
        if i.ident.is_none() {
            self.row(
                "item-macro",
                &tokens(&i.mac.path),
                i.span(),
                None,
                "",
                &i.attrs,
            );
        }
        if i.mac
            .path
            .segments
            .last()
            .is_some_and(|s| s.ident == "thread_local")
        {
            // Parse the actual static items in the token stream rather than
            // guessing their types from the macro name.
            match syn::parse2::<File>(i.mac.tokens.clone()) {
                Ok(file) if !file.items.is_empty() => {
                    self.within("thread_local!".into(), &i.attrs, |s| s.visit_file(&file))
                }
                _ => self.row(
                    "macro-review",
                    "thread_local",
                    i.span(),
                    None,
                    "unparsed-static",
                    &i.attrs,
                ),
            }
        }
    }
}

// Scoped P8 source correspondence, not typeck selection of Into or a World permission.
// syn extra-traits compare token structure (not whitespace/spans); the coordinates below
// are a separate join to the reviewed registry and native structural receiver rows.
fn visible_roots(rel: &str, file: &File) -> std::result::Result<(), &'static str> {
    const NAMES: [&str; 12] = ["id", "target_boss_id", "pos", "vel", "health", "status",
        "tier", "radius", "is_undead", "is_elite", "is_hero", "hero_enrage_timer"];
    fn method<'a>(file: &'a File, owner: &str, name: &str) -> Option<&'a ImplItemFn> {
        let mut matches = file.items.iter().filter_map(|i| match i {
            Item::Impl(i) if i.trait_.is_none() && i.attrs.is_empty() &&
                matches!(i.self_ty.as_ref(), Type::Path(t) if t.qself.is_none() && t.path.is_ident(owner)) => Some(i),
            _ => None,
        }).flat_map(|i| &i.items).filter_map(|item| match item {
            ImplItem::Fn(f) if f.sig.ident == name && f.attrs.is_empty() => Some(f), _ => None,
        });
        let f = matches.next()?;
        matches.next().is_none().then_some(f)
    }
    let line = |span: proc_macro2::Span| span.start().line;
    match rel {
        "src/network/snapshot_projection.rs" => {
            if !guard(&file.attrs).is_empty() { return Err("guest conversion scope"); }
            let expected_use: Item = parse_quote!(use super::snapshot_v1 as wire;);
            if file.items.iter().filter(|i| **i == expected_use).count() != 1 { return Err("guest wire import"); }
            let owner: Type = parse_quote!(crate::ecs::mobs::VisibleMob);
            let mut selected = file.items.iter().filter_map(|i| match i {
                Item::Impl(i) if *i.self_ty == owner && i.trait_.as_ref().is_some_and(|(_, p, _)| *p == parse_quote!(From<wire::Mob>)) => Some(i),
                _ => None,
            });
            let i = selected.next().ok_or("guest conversion owner")?;
            let [ImplItem::Fn(f)] = i.items.as_slice() else { return Err("guest conversion body"); };
            let expected_sig: Signature = parse_quote!(fn from(mob: wire::Mob) -> Self);
            if selected.next().is_some() || !i.attrs.is_empty() || !f.attrs.is_empty()
                || i.defaultness.is_some() || i.unsafety.is_some() || i.generics != Generics::default()
                || i.trait_.as_ref().is_some_and(|(bang,_,_)| bang.is_some())
                || f.sig != expected_sig { return Err("guest conversion scope"); }
            let [Stmt::Expr(Expr::Struct(init), None)] = f.block.stmts.as_slice() else { return Err("guest conversion return"); };
            if !init.attrs.is_empty() || init.qself.is_some() || !init.path.is_ident("Self") ||
                init.rest.is_some() || init.fields.len() != NAMES.len() { return Err("guest conversion fields"); }
            for (n, v) in init.fields.iter().enumerate() {
                let id = proc_macro2::Ident::new(NAMES[n], proc_macro2::Span::call_site());
                let rhs: Expr = match NAMES[n] {
                    "id" => parse_quote!(mob.id as usize),
                    "pos" | "vel" | "health" | "status" => parse_quote!(mob.#id.into()),
                    _ => parse_quote!(mob.#id),
                };
                if !v.attrs.is_empty() || v.colon_token.is_none() || v.member != Member::Named(id) ||
                    v.expr != rhs || line(v.span()) != 410+n { return Err("guest VisibleMob RHS or registry locator"); }
            }
        }
        "src/network/snapshot_v1.rs" => {
            if !guard(&file.attrs).is_empty() { return Err("wire Mob declaration"); }
            let mut decl = file.items.iter().filter_map(|i| match i {
                Item::Struct(s) if s.ident == "Mob" => Some(s), _ => None,
            });
            let s = decl.next().ok_or("wire Mob declaration")?;
            let tys = ["u64", "Option<u8>", "NetVec2", "NetVec2", "Health", "StatusEffects",
                "u8", "f32", "bool", "bool", "bool", "f32"];
            if decl.next().is_some() || !guard(&s.attrs).is_empty() || s.fields.len() != NAMES.len()
                || s.fields.iter().enumerate().any(|(n,f)| f.ident.as_ref().is_none_or(|id| id != NAMES[n])
                    || !f.attrs.is_empty() || tokens(&f.ty).replace(' ', "") != tys[n])
                { return Err("wire Mob field types"); }
        }
        "src/ecs/mobs.rs" => {
            if !guard(&file.attrs).is_empty() { return Err("guest push owner"); }
            let push = method(file, "VisibleMobs", "push").ok_or("guest push owner")?;
            let want: ImplItemFn = parse_quote!(pub fn push(&mut self, mob: VisibleMob) {
                self.reserve(1); self.push_reserved(mob); self.check_lengths(self.len());
            });
            let f = method(file, "VisibleMobs", "push_reserved").ok_or("guest append owner")?;
            let sig: Signature = parse_quote!(fn push_reserved(&mut self, mob: VisibleMob));
            if *push != want || f.sig != sig || f.block.stmts.len() != NAMES.len() { return Err("guest push forwarding"); }
            for (n,s) in f.block.stmts.iter().enumerate() {
                let id = proc_macro2::Ident::new(NAMES[n], proc_macro2::Span::call_site());
                let want: Stmt = parse_quote!(self.#id.push(mob.#id););
                if *s != want || line(s.span()) != 113+n { return Err("guest column append RHS"); }
            }
        }
        "src/network/client_projection.rs" => {
            if !guard(&file.attrs).is_empty() { return Err("guest accept owner"); }
            let f = method(file, "ClientProjection", "accept_at").ok_or("guest accept owner")?;
            let sig: Signature = parse_quote!(fn accept_at(&mut self, mut snapshot: WorldSnapshot,
                local_id: PlayerId, received: Instant, now: Instant,) -> bool);
            let gate: Stmt = parse_quote!(if !snapshot.valid_bosses() || !snapshot.ids_fit_projection() { return false; });
            let sequence: Block = parse_quote!({ self.mobs.clear(); self.mobs.reserve(snapshot.mobs.len());
                for mob in snapshot.mobs { self.mobs.push(mob.into()); } });
            let s = &f.block.stmts;
            if f.sig != sig || s.get(1) != Some(&gate) || s.windows(3).filter(|win|
                *win == sequence.stmts.as_slice() && line(win[0].span()) == 255).count() != 1
                { return Err("guest selected input/accepted replacement route"); }
        }
        _ => (),
    }
    Ok(())
}

fn scan(root: &Path, cfg: &Value) -> std::result::Result<Value, Box<dyn std::error::Error>> {
    let mut files = BTreeMap::new();
    let root = root.canonicalize()?;
    for name in cfg["covered_files"]
        .as_array()
        .ok_or("missing covered_files")?
    {
        let rel = name.as_str().ok_or("missing source path")?;
        let path = Path::new(rel);
        if !rel.ends_with(".rs")
            || !(rel.starts_with("sim/") || rel.starts_with("src/"))
            || rel.contains(['\\', ':'])
            || !path.components().all(|c| matches!(c, Component::Normal(_)))
            || files.contains_key(rel)
        {
            return Err(format!("invalid or duplicate source path: {rel}").into());
        }
        let file = root.join(path).canonicalize()?;
        if !file.starts_with(&root) {
            return Err("source outside root".into());
        }
        let source = fs::read_to_string(file)?.replace("\r\n", "\n");
        let sha: String = Sha256::digest(&source)
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect();
        let parsed = syn::parse_file(&source).map_err(|e| format!("{rel}: {e}"))?;
        visible_roots(rel, &parsed).map_err(|e| format!("{rel}: {e}"))?;
        let mut facts = Facts::default();
        facts.visit_file(&parsed);
        files.insert(
            rel,
            json!({"sha256_lf":sha, "imports":facts.imports, "rows":facts.declarations}),
        );
    }
    for required in ["src/network/snapshot_projection.rs", "src/network/snapshot_v1.rs",
                     "src/ecs/mobs.rs", "src/network/client_projection.rs"] {
        if !files.contains_key(required) { return Err(format!("missing guest mapping source: {required}").into()); }
    }
    if files.is_empty() {
        return Err("empty source inventory".into());
    }
    Ok(json!({"schema":"anti-vs/syn-types/1","files":files}))
}

fn main() -> std::result::Result<(), Box<dyn std::error::Error>> {
    let mut args = env::args_os().skip(1);
    let root = PathBuf::from(args.next().ok_or("expected repository root")?);
    let cfg: Value = serde_json::from_slice(&fs::read(args.next().ok_or("expected cfg.json")?)?)?;
    if args.next().is_some() {
        return Err("unexpected argument".into());
    }
    serde_json::to_writer(std::io::stdout().lock(), &scan(&root, &cfg)?)?;
    Ok(())
}
