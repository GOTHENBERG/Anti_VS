//! Static Cargo target/module matrix. Run the executable with the checkout root.
//! Each case is one crate, not a workspace build. Branch counts evaluate predicates
//! in included files; they do not claim a parent statement ran or a macro expanded.
#![forbid(unsafe_code)]

use proc_macro2::{Delimiter, TokenStream, TokenTree};
use quote::ToTokens;
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    env, fs,
    path::{Component, Path, PathBuf},
    process::Command,
};
use syn::{Attribute, Expr, Item, Lit, Meta, Token, punctuated::Punctuated, visit::Visit};

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
type Set = BTreeSet<String>;
const TRIPLES: [&str; 2] = ["x86_64-pc-windows-msvc", "x86_64-unknown-linux-gnu"];

fn output(root: &Path, program: &str, args: &[&str]) -> Result<String> {
    let result = Command::new(program)
        .current_dir(root)
        .args(args)
        .output()?;
    if !result.status.success() {
        return Err(format!("{program}: {}", String::from_utf8_lossy(&result.stderr)).into());
    }
    Ok(String::from_utf8(result.stdout)?)
}

// Cargo already exposes implicit optional-dependency features in metadata.
// Forwarded dependency features are enumerated at their own target.
fn feature_sets(features: &Value) -> Result<BTreeSet<Set>> {
    let map = features.as_object().ok_or("missing Cargo features")?;
    if map.len() > 16 {
        return Err("review feature matrix size".into());
    }
    let mut sets = BTreeSet::new();
    for mask in 0..(1 << map.len()) {
        let mut set = Set::new();
        for (i, name) in map.keys().enumerate() {
            if mask & (1 << i) != 0 {
                set.insert(name.clone());
            }
        }
        loop {
            let before = set.len();
            for name in set.clone() {
                for dep in map[&name].as_array().ok_or("feature edges")? {
                    let edge = dep.as_str().ok_or("feature edge")?;
                    if !edge.starts_with("dep:") && !edge.contains('/') {
                        if !map.contains_key(edge) {
                            return Err(format!("unknown feature edge {edge}").into());
                        }
                        set.insert(edge.to_owned());
                    }
                }
            }
            if before == set.len() {
                break;
            }
        }
        sets.insert(set);
    }
    Ok(sets)
}

type Args = Punctuated<Meta, Token![,]>;
fn args(list: &syn::MetaList) -> syn::Result<Args> {
    list.parse_args_with(Args::parse_terminated)
}

struct Config {
    known: Set,
    enabled: Set,
}

impl Config {
    fn evaluate(&self, predicate: &Meta) -> Result<bool> {
        if let Meta::List(list) = predicate {
            // Evaluate even short-circuited arguments: unknown inputs need review.
            let values = args(list)?
                .iter()
                .map(|x| self.evaluate(x))
                .collect::<Result<Vec<_>>>()?;
            if list.path.is_ident("all") {
                return Ok(values.iter().all(|v| *v));
            }
            if list.path.is_ident("any") {
                return Ok(values.iter().any(|v| *v));
            }
            if list.path.is_ident("not") && values.len() == 1 {
                return Ok(!values[0]);
            }
        }
        let key = predicate.to_token_stream().to_string();
        if !self.known.contains(&key) {
            return Err(format!("unreviewed cfg predicate {key}").into());
        }
        Ok(self.enabled.contains(&key))
    }

    fn selected(&self, attrs: &[Attribute]) -> Result<(bool, Option<String>)> {
        let mut active = true;
        let mut path = None;
        let mut pending: Vec<_> = attrs.iter().map(|a| a.meta.clone()).collect();
        while let Some(meta) = pending.pop() {
            if meta.path().is_ident("cfg") {
                active &= self.evaluate(&meta.require_list()?.parse_args()?)?;
            } else if meta.path().is_ident("cfg_attr") {
                let mut list = args(meta.require_list()?)?.into_iter();
                if self.evaluate(&list.next().ok_or("empty cfg_attr")?)? {
                    pending.extend(list);
                }
            } else if meta.path().is_ident("path") {
                let Expr::Lit(expr) = &meta.require_name_value()?.value else {
                    return Err("unsupported module path".into());
                };
                let Lit::Str(name) = &expr.lit else {
                    return Err("non-string path".into());
                };
                if path.replace(name.value()).is_some() {
                    return Err("duplicate path".into());
                }
            }
        }
        Ok((active, path))
    }
}

// Keep predicates inside opaque token trees separate from parsed AST predicates.
// Also flag unsupported source inclusion and block-local modules.
#[derive(Default)]
struct Inventory {
    sites: Vec<(usize, usize, &'static str, syn::Result<Meta>)>,
    modules: usize,
    errors: usize,
    includes: usize,
}

impl Inventory {
    fn collect(&mut self, meta: &Meta, token_only: bool) {
        let kind = if meta.path().is_ident("cfg") {
            "cfg"
        } else if meta.path().is_ident("cfg_attr") {
            "cfg_attr"
        } else {
            return;
        };
        let at = meta.path().segments[0].ident.span().start();
        let pred = meta.require_list().and_then(|l| {
            if kind == "cfg" {
                return l.parse_args();
            }
            let mut nested = args(l)?.into_iter();
            let first = nested
                .next()
                .ok_or_else(|| syn::Error::new_spanned(l, "empty cfg_attr"))?;
            for attr in nested {
                self.collect(&attr, token_only)
            }
            Ok(first)
        });
        self.sites.push((
            at.line,
            at.column,
            if token_only { "macro-token" } else { kind },
            pred,
        ));
    }
    fn tokens(&mut self, stream: TokenStream) {
        let mut hash = false;
        for token in stream {
            if let TokenTree::Group(g) = &token {
                if hash
                    && g.delimiter() == Delimiter::Bracket
                    && let Ok(meta) = syn::parse2(g.stream())
                {
                    self.collect(&meta, true)
                }
                self.tokens(g.stream());
            }
            hash = matches!(token, TokenTree::Punct(p) if p.as_char() == '#');
        }
    }
}

impl<'ast> Visit<'ast> for Inventory {
    fn visit_attribute(&mut self, attr: &'ast Attribute) {
        self.collect(&attr.meta, false)
    }
    fn visit_item_mod(&mut self, m: &'ast syn::ItemMod) {
        self.modules += 1;
        syn::visit::visit_item_mod(self, m);
    }
    fn visit_macro(&mut self, m: &'ast syn::Macro) {
        let name = &m.path.segments.last().unwrap().ident;
        if name == "cfg" {
            let at = name.span().start();
            self.sites
                .push((at.line, at.column, "cfg!", m.parse_body()));
        }
        self.includes += usize::from(name == "include");
        self.errors += usize::from(name == "compile_error");
        self.tokens(m.tokens.clone());
    }
}

struct Source {
    syntax: syn::File,
    predicates: Vec<(String, Meta)>,
}
type Sources = BTreeMap<String, Source>;

fn graph_items(items: &[Item]) -> (usize, usize) {
    let (mut mods, mut errors) = (0, 0);
    for item in items {
        match item {
            Item::Mod(m) => {
                mods += 1;
                if let Some((_, nested)) = &m.content {
                    let (a, b) = graph_items(nested);
                    mods += a;
                    errors += b;
                }
            }
            Item::Macro(m) if m.mac.path.is_ident("compile_error") => errors += 1,
            _ => {}
        }
    }
    (mods, errors)
}

fn parse(path: &str, text: &str) -> Result<Source> {
    let syntax = syn::parse_file(text)?;
    let mut inventory = Inventory::default();
    inventory.visit_file(&syntax);
    if inventory.includes != 0
        || (inventory.modules, inventory.errors) != graph_items(&syntax.items)
    {
        return Err(
            format!("{path}: review include!, local module or non-item compile_error!").into(),
        );
    }
    let mut predicates = vec![];
    for (line, column, kind, pred) in inventory.sites {
        predicates.push((format!("{path}:{line}:{column}:{kind}"), pred?));
    }
    Ok(Source { syntax, predicates })
}

fn load(root: &Path, dir: &Path, sources: &mut Sources) -> Result<()> {
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let p = entry.path();
        let ty = entry.file_type()?;
        if ty.is_symlink() {
            return Err(format!("symlink {}", p.display()).into());
        }
        if ty.is_dir() && entry.file_name() != "target" {
            load(root, &p, sources)?;
        } else if ty.is_file() && p.extension().is_some_and(|e| e == "rs") {
            let name = p
                .strip_prefix(root)?
                .to_str()
                .ok_or("source path")?
                .replace('\\', "/");
            let source =
                parse(&name, &fs::read_to_string(p)?).map_err(|e| format!("{name}: {e}"))?;
            sources.insert(name, source);
        }
    }
    Ok(())
}

fn relative(path: &Path) -> Result<String> {
    let mut parts = vec![];
    for part in path.components() {
        match part {
            Component::Normal(p) => parts.push(p.to_str().ok_or("module path")?),
            Component::CurDir => (),
            Component::ParentDir if parts.pop().is_some() => (),
            _ => return Err(format!("invalid module path {}", path.display()).into()),
        }
    }
    Ok(parts.join("/"))
}

#[derive(Default)]
struct Graph {
    files: Set,
    rejection: Set,
}

impl Graph {
    fn checked(repo: &Sources, cfg: &Config, start: &str, features: &Set) -> Result<Self> {
        let mut graph = Self::default();
        graph.file(repo, cfg, start, false)?;
        let qa_conflict = start == "src/main.rs"
            && features.contains("qa-panel")
            && features.contains("iroh-net");
        if graph.rejection.len() != usize::from(qa_conflict) {
            return Err(format!(
                "unexpected compile_error! set: {features:?} {:?}",
                graph.rejection
            )
            .into());
        }
        Ok(graph)
    }

    fn file(&mut self, repo: &Sources, cfg: &Config, path: &str, implicit: bool) -> Result<()> {
        let source = &repo
            .get(path)
            .ok_or_else(|| format!("missing {path}"))?
            .syntax;
        if !self.files.insert(path.to_owned()) {
            return Err(format!("repeated or cyclic module {path}").into());
        }
        let file = Path::new(path);
        let base = file.parent().ok_or("root file")?;
        let directory = if implicit && !file.ends_with("mod.rs") {
            file.with_extension("")
        } else {
            base.to_owned()
        };
        if cfg.selected(&source.attrs)?.0 {
            self.items(repo, cfg, path, &source.items, base, &directory)?;
        }
        Ok(())
    }

    fn items(
        &mut self,
        repo: &Sources,
        cfg: &Config,
        file: &str,
        items: &[Item],
        base: &Path,
        directory: &Path,
    ) -> Result<()> {
        let mut names = Set::new();
        for item in items {
            let Item::Mod(m) = item else {
                if let Item::Macro(mac) = item
                    && mac.mac.path.is_ident("compile_error")
                    && cfg.selected(&mac.attrs)?.0
                {
                    self.rejection.insert(format!(
                        "{file}:{}",
                        mac.mac.path.segments[0].ident.span().start().line
                    ));
                }
                continue;
            };
            let (active, path) = cfg.selected(&m.attrs)?;
            if !active {
                continue;
            }
            let name = m.ident.to_string();
            if !names.insert(name.clone()) {
                return Err(format!("duplicate {name} in {file}").into());
            }
            if let Some((_, nested)) = &m.content {
                let inside = path.map_or_else(|| directory.join(name), |p| base.join(p));
                self.items(repo, cfg, file, nested, &inside, &inside)?;
            } else if let Some(path) = path {
                self.file(repo, cfg, &relative(&base.join(path))?, false)?;
            } else {
                let flat = relative(&directory.join(format!("{name}.rs")))?;
                let sub = relative(&directory.join(&name).join("mod.rs"))?;
                let one = match (repo.contains_key(&flat), repo.contains_key(&sub)) {
                    (true, false) => flat,
                    (false, true) => sub,
                    _ => return Err(format!("expected exactly one of {flat}, {sub}").into()),
                };
                self.file(repo, cfg, &one, true)?;
            }
        }
        Ok(())
    }
}

#[derive(Default)]
struct Coverage {
    covered: Set,
    branches: BTreeMap<String, (String, [usize; 4])>,
}

impl Coverage {
    fn record(&mut self, repo: &Sources, cfg: &Config, graph: &Graph) -> Result<()> {
        let rejected = !graph.rejection.is_empty();
        for file in &graph.files {
            if !rejected {
                self.covered.insert(file.clone());
            }
            for (site, pred) in &repo[file].predicates {
                let active = cfg.evaluate(pred).map_err(|e| format!("{site}: {e}"))?;
                let (_, counts) = self
                    .branches
                    .entry(site.clone())
                    .or_insert_with(|| (pred.to_token_stream().to_string(), [0usize; 4]));
                counts[2 * usize::from(rejected) + usize::from(active)] += 1;
            }
        }
        Ok(())
    }
}

fn run(root: &Path) -> Result<Value> {
    let metadata: Value = serde_json::from_str(&output(
        root,
        "cargo",
        &[
            "metadata",
            "--no-deps",
            "--format-version=1",
            "--locked",
            "--offline",
        ],
    )?)?;
    let mut repo = Sources::new();
    for dir in ["src", "sim"] {
        load(root, &root.join(dir), &mut repo)?
    }
    let mut platforms = BTreeMap::new();
    let mut known = Set::from(["test".into(), "debug_assertions".into()]);
    for triple in TRIPLES {
        let mut flags = Set::new();
        for line in output(root, "rustc", &["--print", "cfg", "--target", triple])?.lines() {
            flags.insert(syn::parse_str::<Meta>(line)?.to_token_stream().to_string());
        }
        flags.remove("debug_assertions");
        known.extend(flags.iter().cloned());
        platforms.insert(triple, flags);
    }
    let mut cases = vec![];
    let mut coverage = Coverage::default();
    for package in metadata["packages"].as_array().ok_or("packages")? {
        let sets = feature_sets(&package["features"])?;
        let mut cfg = Config {
            known: known.clone(),
            enabled: Set::new(),
        };
        for name in package["features"].as_object().unwrap().keys() {
            cfg.known.insert(format!("feature = {name:?}"));
        }
        for target in package["targets"].as_array().ok_or("targets")? {
            let kind = target["kind"][0].as_str().ok_or("kind")?;
            if !matches!(kind, "lib" | "bin" | "test") || target.get("required-features").is_some()
            {
                return Err(format!("review Cargo target {}", target["name"]).into());
            }
            let src =
                PathBuf::from(target["src_path"].as_str().ok_or("src_path")?).canonicalize()?;
            let start = relative(src.strip_prefix(root)?)?;
            for (triple, flags) in &platforms {
                for features in &sets {
                    for (test, debug) in
                        [(true, true), (true, false), (false, true), (false, false)]
                    {
                        if (!test && kind == "test") || (test && target["test"] != true) {
                            continue;
                        }
                        cfg.enabled.clone_from(flags);
                        if debug {
                            cfg.enabled.insert("debug_assertions".into());
                        }
                        if test {
                            cfg.enabled.insert("test".into());
                        }
                        cfg.enabled
                            .extend(features.iter().map(|f| format!("feature = {f:?}")));
                        let graph = Graph::checked(&repo, &cfg, &start, features)?;
                        coverage.record(&repo, &cfg, &graph)?;
                        cases.push(json!({
                            "triple": triple, "package": package["name"], "target": target["name"],
                            "kind": kind, "features": features, "test": test, "debug_assertions": debug,
                            "files": graph.files, "rejected": !graph.rejection.is_empty(), "compile_error_sites": graph.rejection
                        }));
                    }
                }
            }
        }
    }
    let missing: Vec<_> = repo
        .keys()
        .filter(|k| !coverage.covered.contains(*k))
        .collect();
    if !missing.is_empty() {
        return Err(format!("files in no supported context: {missing:?}").into());
    }
    Ok(json!({
        "cases": cases, "covered_files": coverage.covered, "branches": coverage.branches,
        "predicate_count_order": ["supported_false", "supported_true", "rejected_false", "rejected_true"]
    }))
}

fn main() -> Result<()> {
    let [root]: [_; 1] = env::args_os()
        .skip(1)
        .collect::<Vec<_>>()
        .try_into()
        .map_err(|_| "usage: check_cfg CHECKOUT")?;
    println!("{}", run(&PathBuf::from(root).canonicalize()?)?);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use syn::parse_quote;

    fn platform(test: bool) -> Config {
        let known = Set::from(["test".into(), "unix".into(), "windows".into()]);
        let mut enabled = Set::from(["unix".into()]);
        if test {
            enabled.insert("test".into());
        }
        Config { known, enabled }
    }

    fn modules(items: &[(&str, &str)]) -> Sources {
        items
            .iter()
            .map(|(name, text)| (name.to_string(), parse(name, text).unwrap()))
            .collect()
    }

    #[test]
    fn default_enables_iroh_and_deduplicates_local_combinations() {
        let features = json!({"default":["iroh-net"], "iroh-net":["dep:iroh"], "x":["sim/x"]});
        let sets = feature_sets(&features).unwrap();
        assert_eq!(sets.len(), 6);
        assert!(
            sets.iter()
                .all(|s| !s.contains("default") || s.contains("iroh-net"))
        );
    }

    #[test]
    fn predicates_fail_closed_even_inside_false_conjunctions() {
        let cfg = platform(false);
        assert!(
            cfg.evaluate(&parse_quote!(all(not(test), any(unix, windows))))
                .unwrap()
        );
        assert!(
            cfg.evaluate(&parse_quote!(all(test, feature = "typo")))
                .is_err()
        );
        assert!(cfg.evaluate(&parse_quote!(not(unix, windows))).is_err());
        assert!(cfg.evaluate(&parse_quote!(unknown(unix))).is_err());
    }

    #[test]
    fn paths_respect_inline_modules_and_cfg_attr() {
        let repo = modules(&[
            ("src/lib.rs", "mod a; #[cfg(windows)] mod absent;"),
            (
                "src/a.rs",
                r#"mod b { #[cfg_attr(test, path="../../alternate.rs")] mod c; }"#,
            ),
            ("src/a/b/c.rs", ""),
            ("src/alternate.rs", "mod leaf;"),
            ("src/leaf/mod.rs", ""),
        ]);
        for test in [true, false] {
            let graph = Graph::checked(&repo, &platform(test), "src/lib.rs", &Set::new()).unwrap();
            assert_eq!(graph.files.contains("src/a/b/c.rs"), !test);
            assert_eq!(graph.files.contains("src/leaf/mod.rs"), test);
        }
    }

    #[test]
    fn ambiguous_missing_or_outside_paths_and_unmodeled_inclusions_are_rejected() {
        let mut repo = modules(&[("src/lib.rs", "mod a;")]);
        let fails = |sources: &Sources| {
            Graph::checked(sources, &platform(false), "src/lib.rs", &Set::new()).is_err()
        };
        assert!(fails(&repo));
        repo.extend(modules(&[("src/a.rs", ""), ("src/a/mod.rs", "")]));
        assert!(fails(&repo));
        assert!(relative(Path::new("src/../../other")).is_err());
        assert!(parse("lib.rs", r#"include!("unknown.rs");"#).is_err());
        assert!(parse("lib.rs", "fn f() { mod hidden {} }").is_err());
    }

    #[test]
    fn only_qa_plus_network_may_select_compile_error() {
        let repo = modules(&[("src/main.rs", r#"#[cfg(test)] compile_error!("test");"#)]);
        let conflict = Set::from(["qa-panel".into(), "iroh-net".into()]);
        assert!(Graph::checked(&repo, &platform(false), "src/main.rs", &conflict).is_err());
        assert!(Graph::checked(&repo, &platform(true), "src/main.rs", &Set::new()).is_err());
        assert!(Graph::checked(&repo, &platform(true), "src/main.rs", &conflict).is_ok());
    }

    #[test]
    fn token_tree_cfg_is_visible_but_separate_from_ast() {
        let file = parse(
            "lib.rs",
            r#"
            #[cfg_attr(test, derive(Debug))] struct Row;
            macro_rules! table { () => { #[cfg(unix)] fn f() {} } }
            const W: bool = cfg!(windows);
        "#,
        )
        .unwrap();
        assert_eq!(file.predicates.len(), 3);
        assert!(file.predicates[1].0.ends_with(":macro-token"));
        assert!(file.predicates[2].0.ends_with(":cfg!"));
    }
}
