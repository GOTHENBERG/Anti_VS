//! Strict input/capsule admission. Does not know the user's Windows checkout.
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::{Component, Path, PathBuf},
};
pub type Res<T> = Result<T, &'static str>;
pub fn pass(c: bool, e: &'static str) -> Res<()> {
    if c { Ok(()) } else { Err(e) }
}
pub fn hash(b: &[u8]) -> String {
    Sha256::digest(b)
        .iter()
        .map(|d| format!("{d:02x}"))
        .collect()
}
pub fn pin(s: &str) -> bool {
    s.len() == 64
        && s.bytes()
            .all(|x| x.is_ascii_digit() || (b'a'..=b'f').contains(&x))
}
pub fn st(v: &Value) -> Res<&str> {
    v.as_str().ok_or("manifest-type")
}
pub fn u(v: &Value) -> Res<usize> {
    v.as_u64()
        .and_then(|n| usize::try_from(n).ok())
        .ok_or("manifest-type")
}
pub fn arr(v: &Value) -> Res<&Vec<Value>> {
    v.as_array().ok_or("manifest-type")
}
pub fn object(v: &Value) -> Res<&serde_json::Map<String, Value>> {
    v.as_object().ok_or("manifest-type")
}
pub fn keys(v: &Value, k: &[&str]) -> Res<()> {
    let o = object(v)?;
    pass(
        o.len() == k.len() && k.iter().all(|n| o.contains_key(*n)),
        "manifest-fields",
    )
}
pub fn rel(p: &str) -> Res<()> {
    pass(
        !p.is_empty()
            && p.len() < 180
            && p.split('/').all(|s| {
                let stem = s.split('.').next().unwrap_or("").to_ascii_lowercase();
                !s.is_empty()
                    && s != "."
                    && s != ".."
                    && !s.ends_with('.')
                    && ![
                        "con", "prn", "nul", "aux", "com1", "com2", "com3", "com4", "com5", "com6",
                        "com7", "com8", "com9", "lpt1", "lpt2", "lpt3", "lpt4", "lpt5", "lpt6",
                        "lpt7", "lpt8", "lpt9",
                    ]
                    .contains(&stem.as_str())
                    && s.bytes()
                        .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'.' | b'_' | b'-'))
            }),
        "relative-path",
    )
}
fn regular_no_alias(p: &Path, dir: bool) -> Res<()> {
    let s = fs::symlink_metadata(p).map_err(|_| "missing-input")?;
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        pass(s.file_attributes() & 0x400 == 0, "reparse-or-link")?;
    }
    pass(!s.file_type().is_symlink(), "reparse-or-link")?;
    pass(
        if dir { s.is_dir() } else { s.is_file() },
        "wrong-file-type",
    )
}
pub fn local_root(root: &Path) -> Res<PathBuf> {
    let full = if root.is_absolute() {
        root.to_path_buf()
    } else {
        std::env::current_dir()
            .map_err(|_| "working-directory")?
            .join(root)
    };
    pass(full.is_absolute(), "pack-root-not-absolute")?;
    let mut checked = PathBuf::new();
    let mut count = 0;
    for c in full.components() {
        match c {
            Component::ParentDir => return Err("pack-root-parent"),
            Component::CurDir => {}
            Component::Prefix(p) => {
                #[cfg(windows)]
                {
                    use std::path::Prefix;
                    pass(
                        matches!(p.kind(), Prefix::Disk(_) | Prefix::VerbatimDisk(_)),
                        "nonlocal-pack-root",
                    )?;
                }
                #[cfg(not(windows))]
                let _ = p;
                checked.push(c.as_os_str());
            }
            Component::RootDir => {
                checked.push(c.as_os_str());
                regular_no_alias(&checked, true)?;
            }
            Component::Normal(n) => {
                checked.push(n);
                regular_no_alias(&checked, true)?;
                count += 1;
            }
        }
    }
    pass(count > 0, "pack-root-is-volume")?;
    let stable = checked.canonicalize().map_err(|_| "missing-root")?;
    regular_no_alias(&stable, true)?;
    Ok(stable)
}
pub fn canonical_json(raw: &[u8], err: &'static str) -> Res<Value> {
    let v: Value = serde_json::from_slice(raw).map_err(|_| err)?;
    // Reject duplicate keys as well as noncanonical spacing and key order.
    let pretty = serde_json::to_string_pretty(&v).map_err(|_| err)? + "\n";
    pass(
        pretty.as_bytes() == raw,
        "manifest-not-canonical-or-duplicate-key",
    )?;
    Ok(v)
}
fn locate(root: &Path, p: &str) -> Res<PathBuf> {
    rel(p)?;
    let mut dst = root.to_owned();
    let mut bits = p.split('/').peekable();
    while let Some(b) = bits.next() {
        dst.push(b);
        regular_no_alias(&dst, bits.peek().is_some())?;
    }
    let c = dst.canonicalize().map_err(|_| "missing-input")?;
    pass(c == dst && c.starts_with(root), "path-root")?;
    Ok(dst)
}
pub fn limited(root: &Path, p: &str, n: usize) -> Res<Vec<u8>> {
    use std::io::Read;
    let p = locate(root, p)?;
    let mut f = fs::File::open(p).map_err(|_| "open-input")?;
    let mut b = vec![];
    pass(
        f.metadata().map_err(|_| "open-input")?.len() <= n as u64,
        "byte-cap",
    )?;
    f.by_ref()
        .take(n as u64 + 1)
        .read_to_end(&mut b)
        .map_err(|_| "read-input")?;
    pass(b.len() <= n, "byte-cap")?;
    Ok(b)
}
#[derive(Copy, Clone)]
struct Shape {
    name: &'static str,
    src: &'static str,
    kind: &'static str,
    scope: &'static str,
    ranges: &'static [(usize, usize)],
}
const SHAPES: &[Shape] = &[
    Shape {
        name: "app-render",
        src: "src/main.rs",
        kind: "module",
        scope: "fx",
        ranges: &[(24, 24)],
    },
    Shape {
        name: "render-mod",
        src: "src/render/mod.rs",
        kind: "module",
        scope: "fx",
        ranges: &[(12, 12)],
    },
    Shape {
        name: "sim-ecs",
        src: "src/simulation_lib.rs",
        kind: "module",
        scope: "combat",
        ranges: &[(14, 14)],
    },
    Shape {
        name: "ecs-systems",
        src: "src/ecs/mod.rs",
        kind: "module",
        scope: "combat",
        ranges: &[(2, 2)],
    },
    Shape {
        name: "systems-combat",
        src: "src/ecs/systems/mod.rs",
        kind: "module",
        scope: "combat",
        ranges: &[(3, 3)],
    },
    Shape {
        name: "fx-body",
        src: "src/render/renderer.rs",
        kind: "function-prefix",
        scope: "fx",
        ranges: &[(87, 99), (251, 548)],
    },
    Shape {
        name: "match-view",
        src: "src/ecs/world.rs",
        kind: "item",
        scope: "fx",
        ranges: &[(380, 393)],
    },
    Shape {
        name: "render-frame",
        src: "src/window_presentation.rs",
        kind: "item",
        scope: "fx",
        ranges: &[(68, 73)],
    },
    Shape {
        name: "boss-alias",
        src: "src/ecs/world.rs",
        kind: "item",
        scope: "fx",
        ranges: &[(344, 344)],
    },
    Shape {
        name: "boss-table",
        src: "src/ecs/bosses.rs",
        kind: "macro-contract",
        scope: "fx",
        ranges: &[(7, 9), (24, 24), (26, 26), (42, 43), (47, 47)],
    },
    Shape {
        name: "boss-inventory",
        src: "src/ecs/components/inventory.rs",
        kind: "item",
        scope: "fx",
        ranges: &[(276, 303)],
    },
    Shape {
        name: "slot-types",
        src: "src/ecs/components/inventory.rs",
        kind: "item",
        scope: "fx",
        ranges: &[(133, 142), (145, 148)],
    },
    Shape {
        name: "weapon-getters",
        src: "src/ecs/components/inventory.rs",
        kind: "inventory-methods",
        scope: "fx",
        ranges: &[(361, 367), (373, 375), (392, 394)],
    },
    Shape {
        name: "combat-init",
        src: "src/ecs/systems/combat.rs",
        kind: "function-prefix",
        scope: "combat",
        ranges: &[(411, 420)],
    },
    Shape {
        name: "director-column",
        src: "src/ecs/directors.rs",
        kind: "macro-contract",
        scope: "combat",
        ranges: &[(3, 5), (22, 22)],
    },
    Shape {
        name: "director-owner",
        src: "src/ecs/world.rs",
        kind: "world-field",
        scope: "combat",
        ranges: &[(451, 451)],
    },
    Shape {
        name: "table-first",
        src: "src/ecs/table.rs",
        kind: "table-method",
        scope: "combat",
        ranges: &[(180, 180)],
    },
];
const META: &[(&str, &str, usize)] = &[
    ("metadata/Cargo.toml", "cargo", 40_000),
    ("metadata/sim/Cargo.toml", "cargo", 40_000),
    ("metadata/Cargo.lock", "cargo", 2_000_000),
    (
        "metadata/docs/architecture/data.toml",
        "registry",
        3_000_000,
    ),
    (
        "metadata/docs/architecture/systems.toml",
        "registry",
        3_000_000,
    ),
    ("metadata/graph.json", "graph", 80_000),
    ("metadata/site-contract.json", "proof", 200_000),
    ("metadata/synthetic-join.json", "synthetic", 100_000),
];
pub(crate) const COMBAT_SCOPE_KIND: &str = "anti-vs-combat-420-scoped-subject-v1";
pub(crate) const BOSS_SIM: &str =
    "876cd4aab849bf6b2711f9752b95066581414bb0b867ed83a442a6d6a0622c13";
pub(crate) const BOSS_TABLE: &str =
    "f10047d53c73084ff3dfaf07e64619051cc04ca99d89b6e2689b0be155701fd2";
pub(crate) const BOSS_BOSSES: &str =
    "53e3596873364e643fc863bc1fc9503a40d0282e4fe4ea016bd7e022c2cbdce2";
pub(crate) const BOSS_SCHEMA: &str =
    "002de29b0684615b4e8e8d55df4a431752a502c7c394b1aa87bf3f89018466c0";
const BOSS_CAP: &str =
    "baeafb66378d36b71ca7eb8ace54d8735fa17de402e485356d9e5795c360c555";
pub struct Bundle {
    pub policy: Value,
    pub manifest: String,
    root: PathBuf,
    index: BTreeMap<String, (String, usize, String)>,
}
impl Bundle {
    pub fn validate_in_local_root(root: PathBuf, want: &str) -> Res<Self> {
        Self::validate_policy(root, want, false)
    }
    pub(crate) fn validate_policy(root: PathBuf, want: &str, scoped: bool) -> Res<Self> {
        let subject = if scoped { "scope_subject_sha256" } else { "source_snapshot_sha256" };
        pass(pin(want), "required-explicit-manifest-sha")?;
        let raw = limited(&root, "policy.json", 90_000)?;
        pass(hash(&raw) == want, "manifest-sha")?;
        let v = canonical_json(&raw, "manifest-json")?;
        keys(
            &v,
            &[
                "version",
                subject,
                "files",
                "sources",
                "boundary_manifest",
                "scopes",
                "portability",
            ],
        )?;
        pass(
            pin(st(&v[subject])?) && if scoped {
                v["version"] == 2 && v["portability"] == COMBAT_SCOPE_KIND
                    && v["scopes"] == json!(["combat-grade"])
            } else {
                v["version"] == 1 && v["portability"] == "portable-pilot-v1"
                    && v["scopes"] == json!(["fx-stock", "fx-synthetic", "combat-grade"])
            },
            "manifest-version-or-scope",
        )?;
        let src = object(&v["sources"])?;
        pass(src.len() == SHAPES.len(), "undeclared-source")?;
        let mut needed = BTreeMap::new();
        for &(name, cl, cap) in META {
            needed.insert(name.to_owned(), (cl, cap));
        }
        let mut digests = BTreeMap::new();
        for row in SHAPES {
            let q = &v["sources"][row.name];
            keys(q, &["source", "full_sha256", "kind", "scope", "ranges"])?;
            let p = st(&q["source"])?;
            rel(p)?;
            pass(
                !p.starts_with("src/network/") && !p.contains("/tests/"),
                "opaque-or-fixture-body-forbidden",
            )?;
            let source_sha = st(&q["full_sha256"])?;
            pass(
                p == row.src && q["scope"] == row.scope && q["kind"] == row.kind && pin(source_sha),
                "source-owner-or-class",
            )?;
            if let Some(old) = digests.insert(p, source_sha) {
                pass(old == source_sha, "mixed-source-receipt")?;
            }
            let ranges = arr(&q["ranges"])?;
            if row.name == "table-first" {
                pass(scoped == (source_sha == BOSS_TABLE), "boss-opt-in-policy-scope")?;
            }
            pass(ranges.len() == row.ranges.len(), "range-scope")?;
            for (i, (actual, &(a, b))) in ranges.iter().zip(row.ranges).enumerate() {
                keys(actual, &["lo", "hi", "asset"])?;
                let f = format!("source/{}-{i}.rs.part", row.name);
                let text = st(&actual["asset"])?;
                rel(text)?;
                pass(
                    actual["lo"] == a && actual["hi"] == b && text == f,
                    "range-scope",
                )?;
                pass(
                    needed
                        .insert(
                            f,
                            (
                                if row.kind == "module" {
                                    "module-fragment"
                                } else {
                                    "ordinary-fragment"
                                },
                                45_000,
                            ),
                        )
                        .is_none(),
                    "duplicate-asset",
                )?;
            }
        }
        // Declared inaccessible endpoints are metadata. Never ask FS if they exist.
        let q = arr(&v["boundary_manifest"])?;
        pass(q.len() == 2, "boundary-count")?;
        for (p, (src, cl, line)) in q.iter().zip([
            (
                "src/network/client_projection.rs",
                "opaque-declaration-only",
                Value::Null,
            ),
            ("src/render/renderer.rs", "fixture-hash-only", json!(875)),
        ]) {
            keys(p, &["source", "class", "sha256", "line"])?;
            pass(
                p["source"] == src
                    && p["class"] == cl
                    && p["line"] == line
                    && pin(st(&p["sha256"])?),
                "boundary-role",
            )?;
            if let Some(h) = digests.get(src) {
                pass(st(&p["sha256"])? == *h, "mixed-source-receipt")?;
            }
        }
        let mut seen = BTreeSet::new();
        let mut index = BTreeMap::new();
        for c in arr(&v["files"])? {
            keys(c, &["id", "class", "sha256", "bytes"])?;
            let id = st(&c["id"])?;
            rel(id)?;
            pass(seen.insert(id.to_ascii_lowercase()), "duplicate-asset")?;
            let (cl, cap) = needed.remove(id).ok_or("unadmitted-asset")?;
            let n = u(&c["bytes"])?;
            let h = st(&c["sha256"])?;
            pass(
                c["class"] == cl && n > 0 && n <= cap && pin(h),
                "asset-role-size-or-sha",
            )?;
            index.insert(id.to_owned(), (h.to_owned(), n, cl.to_owned()));
        }
        pass(needed.is_empty(), "missing-admitted-asset")?;
        let sim_pin = index.get("metadata/sim/Cargo.toml").map(|v| v.0.as_str());
        pass(scoped == (sim_pin == Some(BOSS_SIM)), "boss-opt-in-manifest-scope")?;
        if scoped {
            pass(index.get("source/table-first-0.rs.part").map(|v| v.0.as_str())
                == Some(BOSS_CAP), "scoped-first-cap-drift")?;
        }
        Ok(Self {
            policy: v,
            root,
            manifest: want.to_owned(),
            index,
        })
    }
    pub(crate) fn scoped_input_matches(&self, paths: &Value) -> Res<()> {
        let fixed = [
            ("Cargo.toml", "metadata/Cargo.toml"),
            ("sim/Cargo.toml", "metadata/sim/Cargo.toml"),
            ("Cargo.lock", "metadata/Cargo.lock"),
            ("docs/architecture/data.toml", "metadata/docs/architecture/data.toml"),
            ("docs/architecture/systems.toml", "metadata/docs/architecture/systems.toml"),
        ];
        let supplemental = ["docs/DOD_SOA_ECS_INVENTORY.md", "docs/DOD_SOA_ECS_EXECPLAN.md",
                            "src/ecs/bosses.rs", "src/ecs/boss_schema_audit.rs"];
        let src = SHAPES.iter().filter(|r| r.scope == "combat").collect::<Vec<_>>();
        let names = fixed.iter().map(|(p, _)| *p).chain(supplemental)
            .chain(src.iter().map(|r| r.src)).collect::<Vec<_>>();
        keys(paths, &names)?;
        for (p, asset) in fixed {
            pass(self.asset_pin(asset) == Some(st(&paths[p])?), "scoped-asset-mix")?;
        }
        for r in src {
            pass(self.policy["sources"][r.name]["full_sha256"] == paths[r.src], "scoped-source-mix")?;
        }
        Ok(())
    }
    pub fn asset_pin(&self, p: &str) -> Option<&str> {
        self.index.get(p).map(|v| v.0.as_str())
    }
    pub fn asset(&self, p: &str, cl: &str) -> Res<Vec<u8>> {
        let (want, n, got) = self.index.get(p).ok_or("asset-not-admitted")?;
        pass(got == cl, "wrong-read-class")?;
        let b = limited(&self.root, p, *n)?;
        pass(b.len() == *n && hash(&b) == *want, "asset-byte-drift")?;
        Ok(b)
    }
    pub fn json(&self, p: &str, cl: &str) -> Res<Value> {
        serde_json::from_slice(&self.asset(p, cl)?).map_err(|_| "invalid-artifact-json")
    }
    pub fn source(&self, name: &str, lane: &str) -> Res<String> {
        let q = self.policy["sources"]
            .get(name)
            .ok_or("undeclared-source")?;
        pass(q["scope"] == lane, "scope-cross-read")?;
        let rs = arr(&q["ranges"])?;
        let mut txt = String::new();
        let mut cur = 1;
        let kind = st(&q["kind"])?;
        for range in rs {
            let lo = u(&range["lo"])?;
            let hi = u(&range["hi"])?;
            let entry = st(&range["asset"])?;
            let b = self.asset(
                entry,
                if kind == "module" {
                    "module-fragment"
                } else {
                    "ordinary-fragment"
                },
            )?;
            let s = std::str::from_utf8(&b).map_err(|_| "source-utf8")?;
            pass(
                s.lines().count() == hi - lo + 1
                    && s.ends_with('\n')
                    && !s.contains("#[test]")
                    && !s.contains("#[cfg(test)]")
                    && !s.contains("mod tests"),
                "source-payload-range-or-fixture",
            )?;
            let start = if cur == 1 {
                match kind {
                    "inventory-methods" => Some("impl BossInventory {"),
                    "world-field" => Some("struct World {"),
                    "table-method" => Some("impl TableWitness {"),
                    _ => None,
                }
            } else {
                None
            };
            let pad = lo - cur - usize::from(start.is_some());
            for _ in 0..pad {
                txt.push('\n');
            }
            if let Some(s) = start {
                txt.push_str(s);
                txt.push('\n');
            }
            if kind == "table-method" {
                pass(
                    s.trim() == "pub fn first(&self) -> Option<$row<'_>> { self.get(0) }",
                    "generator-first-contract-drift",
                )?;
                txt.push_str(&s.replace("$row", "RowWitness"));
            } else {
                txt.push_str(s);
            }
            cur = hi + 1;
        }
        match kind {
            "function-prefix" | "inventory-methods" | "world-field" | "table-method" => {
                txt.push_str("}\n")
            }
            "macro-contract" => {
                if lane == "fx" {
                    txt.push_str("}\n}\n}\n")
                } else {
                    txt.push_str("}\n}\n}\n")
                }
            }
            _ => {}
        }
        Ok(txt)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn allowed_portable_paths() {
        for p in [
            "metadata/Cargo.lock",
            "source/fx-body-0.rs.part",
            "metadata/docs/architecture/systems.toml",
        ] {
            assert_eq!(rel(p), Ok(()));
        }
    }
    #[test]
    fn disallowed_alias_paths() {
        for p in [
            "",
            "/absolute",
            "../sibling",
            "a//b",
            "a/./b",
            "a/../b",
            "z\\b",
            "C:/root",
            "NUL",
            "con.txt",
            "foo.",
            "namespace:stream",
        ] {
            assert_eq!(rel(p), Err("relative-path"));
        }
    }
    #[test]
    fn canonical_json_checks_duplicates_and_order() {
        let ok = concat!("{\n", "  \"a\": 1,\n", "  \"b\": 2\n", "}\n").as_bytes();
        let dup = concat!("{\n", "  \"a\": 1,\n", "  \"a\": 1\n", "}\n").as_bytes();
        assert!(canonical_json(ok, "json").is_ok());
        assert_eq!(
            canonical_json(dup, "json"),
            Err("manifest-not-canonical-or-duplicate-key")
        );
    }
    #[test]
    fn parent_component_before_root_lookup() {
        assert!(matches!(
            local_root(&std::env::current_dir().unwrap().join("..")),
            Err("pack-root-parent")
        ));
    }
}
