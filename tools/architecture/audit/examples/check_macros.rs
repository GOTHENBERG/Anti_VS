//! S01.3 source-side review. Scan the union of cfg branches, including tests.
//! Site counts refer to source syntax, never to expansion multiplicity or runtime effects.
#![forbid(unsafe_code)]

use proc_macro2::{Delimiter, Span, TokenStream, TokenTree};
use quote::ToTokens;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{collections::BTreeMap, env, fs, path::Path, process::ExitCode};
use syn::{
    Item, Meta, Token,
    punctuated::Punctuated,
    spanned::Spanned,
    visit::{self, Visit},
};

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
type Sites = BTreeMap<String, Vec<(usize, usize, String)>>;

const EXPRESSIONS: &[&str] = &[
    "assert",
    "assert_eq",
    "assert_ne",
    "concat",
    "debug_assert",
    "debug_assert_eq",
    "eprintln",
    "format",
    "format_args",
    "matches",
    "panic",
    "println",
    "stringify",
    "unreachable",
    "vec",
    "write",
    "writeln",
];

fn sha(input: impl AsRef<[u8]>) -> String {
    Sha256::digest(input)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

fn name(path: &syn::Path) -> String {
    path.to_token_stream().to_string().replace(' ', "")
}

#[derive(Default)]
struct Audit {
    file: String,
    files: usize,
    owner: String,
    declaration: String,
    attributes: Vec<Value>,
    sites: Sites,
    counts: BTreeMap<String, usize>,
    findings: Vec<Value>,
}

impl Audit {
    fn count(&mut self, key: &str) {
        *self.counts.entry(key.into()).or_default() += 1;
    }

    fn unknown(&mut self, span: Span, reason: &str, path: &str) {
        let p = span.start();
        self.findings
            .push(json!({"file":self.file, "line":p.line, "column0":p.column,
            "reason":reason, "name":path}));
    }

    fn review(&mut self, kind: &str, path: &str, span: Span, tokens: impl ToTokens) {
        let p = span.start();
        let key = format!("{} {kind} {path}", self.file);
        let input = format!("{}\n{}", self.owner, tokens.into_token_stream());
        self.sites
            .entry(key)
            .or_default()
            .push((p.line, p.column, sha(input)));
    }

    fn attr(&mut self, meta: &Meta, nested: bool) {
        let path = name(meta.path());
        self.count(&format!("attr:{path}"));
        if !nested
            && matches!(
                path.as_str(),
                "derive" | "global_allocator" | "serde" | "default"
            )
        {
            self.attributes.push(json!([
                self.file,
                meta.span().start().line,
                self.declaration,
                meta.to_token_stream().to_string()
            ]));
        }
        match path.as_str() {
            "cfg_attr" => {
                let parser = Punctuated::<Meta, Token![,]>::parse_terminated;
                if let Ok(list) = meta.require_list().and_then(|l| l.parse_args_with(parser)) {
                    for m in list.iter().skip(1) {
                        self.attr(m, nested);
                    }
                } else {
                    self.unknown(meta.span(), "opaque-cfg-attr", &path);
                }
            }
            "derive" => {
                let parser = Punctuated::<syn::Path, Token![,]>::parse_terminated;
                if let Ok(list) = meta.require_list().and_then(|l| l.parse_args_with(parser)) {
                    for d in list {
                        let trait_path = name(&d);
                        self.count(&format!("derive:{trait_path}"));
                        match trait_path.as_str() {
                            "Clone" | "Copy" | "Debug" | "Default" | "Eq" | "Hash" | "Ord"
                            | "PartialEq" | "PartialOrd" | "Serialize" | "Deserialize"
                            | "serde::Serialize" | "serde::Deserialize" => {}
                            _ => self.unknown(d.span(), "unknown-derive", &trait_path),
                        }
                    }
                } else {
                    self.unknown(meta.span(), "opaque-derive", &path);
                }
                self.review("attribute", &path, meta.span(), meta);
            }
            "global_allocator" | "serde" | "default" => {
                self.review("attribute", &path, meta.span(), meta);
            }
            "allow" | "cfg" | "doc" | "ignore" | "inline" | "link" | "path" | "test" => {}
            // Token grammar inside the exact mob_contract! definition/arguments.
            "views" if nested => self.review("grammar", &path, meta.span(), meta),
            _ => self.unknown(meta.span(), "unknown-attribute", &path),
        }
        if !nested && let Meta::NameValue(value) = meta {
            self.visit_expr(&value.value);
        }
    }

    fn call(&mut self, path: &str, span: Span, tokens: impl ToTokens) {
        self.count(&format!("call:{path}"));
        // Standard expressions can evaluate arbitrary operands. Walk their tokens too.
        // All other names require a reviewed site, even another use of a known macro.
        if !EXPRESSIONS.contains(&path) {
            self.review("call", path, span, tokens);
        }
    }

    // syn leaves macro bodies and custom argument grammars opaque. Inspect token groups
    // recursively, preserving qualified names. Literals and comments are not Rust calls.
    fn nested(&mut self, stream: TokenStream) {
        use TokenTree::{Group, Ident, Punct};
        let t: Vec<_> = stream.into_iter().collect();
        let punct = |i, c| matches!(t.get(i), Some(Punct(p)) if p.as_char() == c);
        for (i, token) in t.iter().enumerate() {
            let Group(group) = token else { continue };
            if group.delimiter() == Delimiter::Bracket
                && ((i > 0 && punct(i - 1, '#'))
                    || (i > 1 && punct(i - 2, '#') && punct(i - 1, '!')))
            {
                match syn::parse2::<Meta>(group.stream()) {
                    Ok(meta) => self.attr(&meta, true),
                    Err(_) => self.unknown(group.span(), "opaque-attribute", "#"),
                }
            } else if i >= 2 && punct(i - 1, '!') && matches!(t[i - 2], Ident(_)) {
                // A negation after a keyword is not a macro path.
                if matches!(
                    t[i - 2].to_string().as_str(),
                    "if" | "while" | "return" | "match" | "break"
                ) {
                    self.nested(group.stream());
                    continue;
                }
                let mut start = i - 2;
                while start >= 2 && punct(start - 1, ':') && punct(start - 2, ':') {
                    start -= 2;
                    if start == 0 || !matches!(t[start - 1], Ident(_)) {
                        break;
                    }
                    start -= 1;
                }
                let path = t[start..i - 1]
                    .iter()
                    .map(ToString::to_string)
                    .collect::<String>();
                self.call(&path, t[start].span(), group);
            } else if i >= 3
                && punct(i - 2, '!')
                && matches!(t[i - 1], Ident(_))
                && matches!(&t[i - 3], Ident(id) if id == "macro_rules")
            {
                self.unknown(t[i - 3].span(), "nested-declaration", &t[i - 1].to_string());
            }
            self.nested(group.stream());
        }
    }

    fn walk(&mut self, root: &Path, dir: &Path) -> Result<()> {
        if fs::symlink_metadata(dir)?.is_symlink() {
            return Err(format!("symbolic link {}", dir.display()).into());
        }
        let mut entries = fs::read_dir(dir)?.collect::<std::io::Result<Vec<_>>>()?;
        entries.sort_by_key(|e| e.file_name());
        for entry in entries {
            let path = entry.path();
            let kind = entry.file_type()?;
            if kind.is_symlink() {
                return Err(format!("symbolic link {}", path.display()).into());
            }
            if kind.is_dir() {
                self.walk(root, &path)?;
            } else if path.extension().is_some_and(|x| x == "rs") {
                self.file = path
                    .strip_prefix(root)?
                    .to_str()
                    .ok_or("non-UTF8 path")?
                    .replace('\\', "/");
                let text = fs::read_to_string(path)?.replace("\r\n", "\n");
                let ast = syn::parse_file(&text).map_err(|e| format!("{}: {e}", self.file))?;
                self.files += 1;
                self.visit_file(&ast);
            }
        }
        Ok(())
    }

    // Revisit external generators when their package sources or toolchain change.
    fn generators(&mut self, root: &Path) -> Result<()> {
        self.file = "rust-toolchain.toml".into();
        let channel = fs::read_to_string(root.join(&self.file))?.replace("\r\n", "\n");
        self.sites
            .insert(self.file.clone(), vec![(0, 0, sha(channel))]);
        self.file = "Cargo.lock".into();
        let lock = fs::read_to_string(root.join(&self.file))?.parse::<toml_edit::DocumentMut>()?;
        let packages = lock
            .get("package")
            .and_then(toml_edit::Item::as_array_of_tables)
            .ok_or("missing packages")?;
        for package in packages {
            let dep = package
                .get("name")
                .and_then(toml_edit::Item::as_str)
                .ok_or("package without name")?;
            if matches!(
                dep,
                "serde" | "serde_derive" | "serde_json" | "tokio" | "tokio-macros" | "macroquad"
            ) {
                let mut fields = vec![];
                for part in ["version", "source", "checksum"] {
                    fields.push(
                        package
                            .get(part)
                            .and_then(toml_edit::Item::as_str)
                            .ok_or("unlocked generator")?,
                    );
                }
                self.sites
                    .entry(format!("Cargo.lock {dep}"))
                    .or_default()
                    .push((0, 0, sha(serde_json::to_vec(&fields)?)));
            }
        }
        Ok(())
    }

    fn compare(&mut self, mut expected: BTreeMap<String, String>) -> Result<Value> {
        let mut locations = BTreeMap::new();
        for (key, inputs) in &self.sites {
            let actual = sha(serde_json::to_vec(inputs)?);
            let lines = inputs.iter().map(|x| x.0).collect::<Vec<_>>();
            if expected.remove(key).as_deref() != Some(&actual) {
                self.findings.push(json!({"site":key, "lines":lines,
                    "reason":"new-or-changed-generator", "observed_sha256":actual}));
            }
            locations.insert(key, lines);
        }
        for key in expected.keys() {
            self.findings
                .push(json!({"site":key, "reason":"missing-generator"}));
        }
        Ok(
            json!({"scope":"source-syntax-all-cfg", "files":self.files, "counts":self.counts,
            "attribute_columns":["file", "line", "declaration", "syntax"], "attributes":self.attributes,
            "review_groups":self.sites.len(), "locations":locations, "findings":self.findings}),
        )
    }
}

impl<'ast> Visit<'ast> for Audit {
    fn visit_item(&mut self, item: &'ast Item) {
        // A derive or serde helper is reviewed together with its annotated declaration.
        let old = std::mem::take(&mut self.owner);
        let outer = std::mem::take(&mut self.declaration);
        let id = match item {
            Item::Struct(s) => Some(&s.ident),
            Item::Enum(e) => Some(&e.ident),
            Item::Union(u) => Some(&u.ident),
            Item::Static(s) => Some(&s.ident),
            _ => None,
        };
        if let Some(id) = id {
            self.declaration = id.to_string();
            self.owner = sha(item.to_token_stream().to_string());
        }
        if let Item::Macro(m) = item
            && m.mac.path.is_ident("macro_rules")
        {
            if let Some(id) = &m.ident {
                self.count("macro_rules");
                self.review("definition", &id.to_string(), id.span(), m);
                self.nested(m.mac.tokens.clone());
                for attr in &m.attrs {
                    self.visit_attribute(attr);
                }
            } else {
                self.unknown(m.span(), "unnamed-macro", "macro_rules");
            }
        } else if matches!(item, Item::Verbatim(_)) {
            self.unknown(item.span(), "opaque-item", "verbatim");
        } else {
            visit::visit_item(self, item);
        }
        self.owner = old;
        self.declaration = outer;
    }

    fn visit_macro(&mut self, mac: &'ast syn::Macro) {
        self.call(&name(&mac.path), mac.span(), mac);
        self.nested(mac.tokens.clone());
    }

    fn visit_attribute(&mut self, attr: &'ast syn::Attribute) {
        self.attr(&attr.meta, false);
    }

    fn visit_use_tree(&mut self, tree: &'ast syn::UseTree) {
        let binding = match tree {
            syn::UseTree::Name(n) => Some(&n.ident),
            syn::UseTree::Rename(r) => Some(&r.rename),
            _ => None,
        };
        if let Some(id) = binding
            && EXPRESSIONS.contains(&id.to_string().as_str())
        {
            self.unknown(id.span(), "possible-macro-shadow", &id.to_string());
        }
        visit::visit_use_tree(self, tree);
    }
}

fn run() -> Result<Value> {
    let args: Vec<_> = env::args_os().skip(1).collect();
    let [root] = args.as_slice() else {
        return Err("usage: check_macros CHECKOUT".into());
    };
    let root = Path::new(root);
    let mut audit = Audit::default();
    for dir in ["src", "sim"] {
        audit.walk(root, &root.join(dir))?;
    }
    audit.generators(root)?;
    audit.compare(serde_json::from_str(include_str!(
        "check_macros/reviewed.json"
    ))?)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scan(src: &str) -> Audit {
        let mut a = Audit {
            file: "demo.rs".into(),
            ..Audit::default()
        };
        a.visit_file(&syn::parse_file(src).unwrap());
        a
    }

    #[test]
    fn nested_qualified_macro_visible_without_matching_comments_or_literals() {
        let a = scan(
            r#"fn f(){ println!("ignored!() {}", vec![module::assert!(hidden!())]); /* bad!() */ }"#,
        );
        assert_eq!(a.sites.len(), 2);
        assert!(a.sites.contains_key("demo.rs call module::assert"));
        assert!(a.sites.contains_key("demo.rs call hidden"));
    }

    #[test]
    fn altered_definition_argument_or_derive_input_requires_review() {
        for (before, after) in [
            (
                "macro_rules! m { () => { 1 } }",
                "macro_rules! m { () => { 2 } }",
            ),
            ("m!(a);", "m!(b);"),
            (
                "#[derive(Serialize)] struct A(u8);",
                "#[derive(Serialize)] struct A(u16);",
            ),
            ("#[serde(default)] struct A;", "#[serde(skip)] struct A;"),
        ] {
            let old = scan(before)
                .sites
                .into_iter()
                .map(|(k, v)| (k, sha(serde_json::to_vec(&v).unwrap())))
                .collect();
            let mut new = scan(after);
            new.compare(old).unwrap();
            assert_eq!(new.findings[0]["reason"], "new-or-changed-generator");
        }
    }

    #[test]
    fn hidden_cfg_derive_import_and_include_are_not_silent() {
        let mut a = scan(
            r#"
            #[cfg_attr(test, cfg_attr(unix, derive(crate::Clone)), mystery)]
            struct T;
            use other::emit as println;
            #[cfg(any())] fn f() { include!("generated.rs"); }
        "#,
        );
        a.compare(BTreeMap::from([("removed".into(), "pin".into())]))
            .unwrap();
        for reason in [
            "unknown-derive",
            "unknown-attribute",
            "possible-macro-shadow",
            "missing-generator",
        ] {
            assert!(a.findings.iter().any(|f| f["reason"] == reason), "{reason}");
        }
        assert!(a.sites.contains_key("demo.rs call include"));
    }

    #[test]
    fn unmodified_standard_expressions_are_not_custom_generators() {
        let mut a = scan("fn f() { assert_eq!(1, 1); println!(\"{}\", format!(\"text\")); }");
        a.compare(BTreeMap::new()).unwrap();
        assert!(a.findings.is_empty());
    }
}

fn main() -> ExitCode {
    match run() {
        Ok(report) => {
            println!("{report}");
            if report["findings"] == json!([]) {
                ExitCode::SUCCESS
            } else {
                ExitCode::FAILURE
            }
        }
        Err(e) => {
            eprintln!("check_macros: {e}");
            ExitCode::FAILURE
        }
    }
}
