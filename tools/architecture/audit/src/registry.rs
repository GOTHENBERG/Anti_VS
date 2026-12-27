//! Documented phase, typed leaf, epoch, and reciprocal check.
use crate::{fence::*, graph::toml};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use toml_edit::{DocumentMut, Table};
pub struct Catalog {
    data: DocumentMut,
    systems: DocumentMut,
}
fn by<'a>(d: &'a DocumentMut, k: &str, n: &str, v: &str) -> Res<&'a Table> {
    let a = d
        .get(k)
        .and_then(toml_edit::Item::as_array_of_tables)
        .ok_or("registry-table-missing")?;
    let all = a
        .iter()
        .filter(|t| t.get(n).and_then(toml_edit::Item::as_str) == Some(v))
        .collect::<Vec<_>>();
    pass(all.len() == 1, "registry-owner-missing-or-duplicate")?;
    Ok(all[0])
}
fn list<'a>(r: &'a Table, k: &str) -> Res<BTreeSet<&'a str>> {
    let v = r
        .get(k)
        .and_then(toml_edit::Item::as_array)
        .ok_or("registry-mask-missing")?;
    let s = v
        .iter()
        .map(|x| x.as_str().ok_or("registry-mask-type"))
        .collect::<Res<BTreeSet<_>>>()?;
    pass(s.len() == v.len(), "registry-read-duplicate")?;
    Ok(s)
}
fn val<'a>(r: &'a Table, k: &str) -> Res<&'a str> {
    r.get(k)
        .and_then(toml_edit::Item::as_str)
        .ok_or("registry-string-field-missing")
}
impl Catalog {
    pub fn new(p: &Bundle) -> Res<Self> {
        Ok(Self {
            data: toml(p, "metadata/docs/architecture/data.toml", "registry")?,
            systems: toml(p, "metadata/docs/architecture/systems.toml", "registry")?,
        })
    }
    fn phase(&self, p: &str) -> Res<&Table> {
        by(&self.systems, "systems", "id", p)
    }
    fn data(&self, p: &str) -> Res<&Table> {
        by(&self.data, "datasets", "id", p)
    }
    fn backref(&self, p: &str) -> Res<BTreeSet<&str>> {
        list(
            by(&self.systems, "dataset_system_join", "dataset", p)?,
            "systems",
        )
    }
    pub fn combat(&self) -> Res<Value> {
        let id = "P1.combat.init";
        let s = self.phase(id)?;
        self.data("kernel.director")?;
        let role = val(s, "scope_note")?;
        pass(
            list(s, "source_refs")?.contains("src/ecs/systems/combat.rs:420")
                && list(s, "source_refs")?.contains("src/ecs/directors.rs:22")
                && list(s, "source_refs")?.contains("src/ecs/table.rs:180"),
            "combat-exact-source-edge",
        )?;
        pass(
            list(s, "reads")?.contains("dp@now")
                && list(s, "resources")?.contains("kernel.director")
                && !list(s, "writes")?.iter().any(|v| v.starts_with("dp@"))
                && self.backref("kernel.director")?.contains(id),
            "combat-read-epoch-or-reciprocal",
        )?;
        pass(
            role.contains("copy grade_pestilence:u32 at dp@now, or pure zero if absent")
                && role.contains("caller owns this Director read, not either resolver")
                && val(s, "cfg")? == "living_combat",
            "combat-registered-typed-role",
        )?;
        Ok(
            json!({"verdict":"pass-scoped","fresh_registry_sites":1,"scope_only":"Combat caller :420; not whole init, P1 or old gates"}),
        )
    }
    pub fn fx(&self, p: &Bundle, links: &[Value], synthetic: bool) -> Res<Value> {
        let id = "P4.F2.world_effects";
        let f = self.phase(id)?;
        let h = self.phase("P4.F2.hud")?;
        let sources = list(f, "source_refs")?;
        let r = list(f, "resources")?;
        pass(
            list(f, "reads")?.contains("view.boss.selected_paint")
                && list(f, "writes")?.contains("device.draw_commands")
                && val(f, "order")?
                    .contains("after projectile and before terminal structure captions")
                && val(f, "source_epoch")?
                    .starts_with("current selected view and render-clock age"),
            "fx-phase-envelope-drift",
        )?;
        pass(
            list(h, "resources")?.contains("kernel.boss.inventory")
                && self.backref("kernel.boss.inventory")?.contains("P4.F2.hud"),
            "hud-distinction-drift",
        )?;
        let mut absent_backref = 0;
        for owner in ["kernel.boss.roster", "kernel.boss.inventory"] {
            self.data(owner)?;
            if !r.contains(owner) && !self.backref(owner)?.contains(id) {
                absent_backref += 1;
            }
        }
        let missing = links
            .iter()
            .filter(|q| !sources.contains(format!("src/render/renderer.rs:{}", q["line"]).as_str()))
            .count();
        pass(
            links.len() == 23 && missing == 23 && absent_backref == 2,
            "stock-registry-no-longer-matches-this-pilot",
        )?;
        if !synthetic {
            return Ok(
                json!({"verdict":"blocked-stock","missing_scoped_source_reads":missing,"missing_owner_reciprocals":absent_backref,"credits":0}),
            );
        }
        // A clearly different entry point and a labelled addendum, never a patch,
        // never read as part of either stock scope.
        let demo = p.json("metadata/synthetic-join.json", "synthetic")?;
        keys(&demo, &["label", "links", "reciprocal"])?;
        pass(
            demo["label"] == "synthetic-projection-only-never-release-credit",
            "synthetic-boundary",
        )?;
        let expected = links
            .iter()
            .map(|v| (v["id"].as_str().unwrap(), v))
            .collect::<BTreeMap<_, _>>();
        let actual = arr(&demo["links"])?;
        pass(
            expected.len() == 23 && actual.len() == 23,
            "synthetic-leaf-denominator",
        )?;
        let mut seen = BTreeSet::new();
        for t in actual {
            keys(
                t,
                &[
                    "id", "source", "line", "owner", "leaf", "mode", "epoch", "phase",
                ],
            )?;
            let i = st(&t["id"])?;
            pass(
                seen.insert(i) && expected.get(i).is_some_and(|d| *d == t),
                "synthetic-owner-phase-leaf-or-duplicate",
            )?;
        }
        let c = &demo["reciprocal"];
        keys(c, &["kernel.boss.roster", "kernel.boss.inventory"])?;
        for owner in ["kernel.boss.roster", "kernel.boss.inventory"] {
            let ids = links
                .iter()
                .filter(|v| v["owner"] == owner)
                .map(|v| v["id"].as_str().unwrap())
                .collect::<BTreeSet<_>>();
            let rev = arr(&c[owner])?;
            let was = rev.iter().map(st).collect::<Res<BTreeSet<_>>>()?;
            pass(
                rev.len() == ids.len() && was == ids,
                "synthetic-reciprocal-drift",
            )?;
        }
        Ok(
            json!({"verdict":"synthetic-join-pass","synthetic_sites":23,"credits":0,"current_stock_missing":23,"no_production_edit":true}),
        )
    }
}

// A selector is a separate comparison, never a different interpretation of a
// reviewed release. Keep phase order; normalize only explicit set-like fields.
pub const SELECTOR: &str = "combat-grade-selector-v1";
const PHASE: &str = "P1.combat.init";
const EDGE: &str = "src/ecs/systems/combat.rs:420";
const CRITICAL: [&str; 5] = [
    EDGE, "src/ecs/systems/combat.rs:422", "src/ecs/systems/combat.rs:427",
    "src/ecs/directors.rs:22", "src/ecs/table.rs:180",
];
const EXTRA_REFS: [(&str, &str); 4] = [
    ("P1.entry.gate", "src/ecs/systems/tick.rs:68"),
    ("P1.entry.ordinary", "src/ecs/systems/tick.rs:90"),
    ("P9.ai.flow.cells", "src/ai/flow_field.rs:12"),
    ("P9.kernel.core.blue_noise", "src/core/blue_noise.rs:10"),
];

fn anchor(x: &str) -> Res<()> {
    let (path, line) = x.split_once(':').ok_or("selector-ref")?;
    rel(path)?;
    // rel permits only ASCII. Every accepted path has one spelling on Windows.
    let folded = path.to_ascii_lowercase();
    let canonical = match folded.as_str() {
        "cargo.toml" => "Cargo.toml",
        "sim/cargo.toml" => "sim/Cargo.toml",
        "docs/dod_soa_ecs_inventory.md" => "docs/DOD_SOA_ECS_INVENTORY.md",
        other => other,
    };
    pass(path == canonical && line.parse::<u32>().is_ok_and(|n| n > 0 && n.to_string() == line),
         "selector-noncanonical-anchor")
}

fn typed(t: &Table) -> Res<Value> {
    let mut value = json!({});
    for (k, item) in t {
        value[k] = if let Some(a) = item.as_array_of_tables() {
            Value::Array(a.iter().map(typed).collect::<Res<_>>()?)
        } else if let Some(m) = item.as_table() {
            typed(m)?
        } else if let Some(a) = item.as_array() {
            json!(a.iter().map(|x| x.as_str().ok_or("selector-array")).collect::<Res<Vec<_>>>()?)
        } else if let Some(s) = item.as_str() {
            json!(s)
        } else if let Some(n) = item.as_integer() {
            json!(n)
        } else {
            json!(item.as_bool().ok_or("selector-scalar")?)
        };
    }
    Ok(value)
}

fn words<'a>(row: &'a Value, key: &str) -> Res<Vec<&'a str>> {
    let mut xs = arr(&row[key])?.iter().map(st).collect::<Res<Vec<_>>>()?;
    xs.sort_unstable();
    pass(xs.iter().all(|s| !s.is_empty() && s.trim() == *s)
        && (key == "source_refs" || xs.windows(2).all(|p| p[0] != p[1])),
        "selector-empty-or-duplicate")?;
    Ok(xs)
}

impl Catalog {
    fn lens(&self) -> Res<Value> {
        self.combat()?;
        let mut root = typed(self.systems.as_table())?;
        let mut phases = root["systems"].take();
        let joins = root["dataset_system_join"].take();
        let counts = &root["coverage_counts"];
        pass(root["schema"] == "anti-vs-systems/1-prepublication"
            && u(&counts["systems"])? == arr(&phases)?.len()
            && u(&counts["datasets_linked"])? == arr(&joins)?.len(), "selector-schema-or-counts")?;
        let mut owners = BTreeMap::new();
        for row in arr(&root["authority_resources"])? {
            pass(owners.insert(st(&row["id"])?, st(&row["dataset"])?).is_none(), "selector-authority")?;
        }
        let editions = object(&root["editions"])?;
        let mut ids = BTreeSet::new();
        let mut inverse = BTreeMap::<String, BTreeSet<String>>::new();
        let mut repeats = Vec::new();
        let mut total = 0;
        for row in phases.as_array_mut().ok_or("selector-phases")? {
            let text = ["id", "checkpoint", "cfg", "apply", "order", "ownership", "parallelism",
                        "query", "reduction", "scope_note", "source_epoch"];
            pass(object(row)?.len() == text.len() + 4 && text.iter().all(|k| {
                row[*k].as_str().is_some_and(|v| *k == "scope_note" || !v.trim().is_empty())
            }), "selector-phase-shape")?;
            let id = st(&row["id"])?;
            let cp = st(&row["checkpoint"])?;
            pass(ids.insert(id.to_owned()) && id.split_once('.').is_some_and(|(p,_)| p == cp),
                 "selector-duplicate-or-checkpoint")?;
            let mut refs = words(row, "source_refs")?;
            pass(!refs.is_empty(), "selector-anchors")?;
            total += refs.len();
            for x in &refs {
                anchor(x)?;
                pass(*x != EDGE || id == PHASE, "selector-anchor-owner")?;
            }
            for p in refs.windows(2).filter(|p| p[0] == p[1]) {
                repeats.push((id.to_owned(), p[0].to_owned()));
            }
            // Bind every claimant by ID, including legitimate shared call sites.
            if id != PHASE { refs.retain(|x| CRITICAL.contains(x)); }
            let resources = words(row, "resources")?;
            for name in &resources {
                inverse.entry((*name).to_owned()).or_default().insert(id.to_owned());
            }
            let protected = matches!(id, PHASE | "P1.combat.mob" | "P1.combat.projectiles");
            let mut selected = if protected {
                let mut full = row.clone();
                full["resources"] = json!(resources);
                full
            } else {
                json!({"id":id, "checkpoint":cp})
            };
            selected["source_refs"] = json!(refs);
            for k in ["reads", "writes"] {
                let mut masks = words(row, k)?;
                if cp == "P1" {
                    for m in &masks {
                        let (base, epoch) = m.split_once('@').ok_or("selector-p1-mask")?;
                        pass(editions.contains_key(epoch) && owners.get(base).is_some_and(|d| resources.contains(d)),
                             "selector-p1-authority-or-edition")?;
                    }
                }
                if !protected {
                    masks.retain(|m| m.split('@').next() == Some("dp"));
                    if !masks.is_empty() { selected["cfg"] = row["cfg"].clone(); }
                }
                selected[k] = json!(masks);
            }
            *row = selected;
        }
        repeats.sort_unstable();
        pass(repeats.iter().map(|(i, x)| (i.as_str(), x.as_str())).eq(EXTRA_REFS),
             "selector-source-ref-multiplicity")?;
        pass(u(&counts["anchored_references"])? == total, "selector-raw-anchor-count")?;
        let mut links = BTreeMap::new();
        for join in arr(&joins)? {
            keys(join, &["dataset", "systems"])?;
            let owner = st(&join["dataset"])?;
            self.data(owner)?;
            let actual = words(join, "systems")?.into_iter().map(str::to_owned).collect::<BTreeSet<_>>();
            pass(inverse.remove(owner).as_ref() == Some(&actual), "selector-nonreciprocal-or-duplicate")?;
            links.insert(owner, if owner == "kernel.director" { json!(actual) } else { Value::Null });
        }
        pass(inverse.is_empty(), "selector-unjoined-dataset")?;
        root["authority_resources"].as_array_mut().ok_or("selector-authority")?
            .sort_unstable_by(|a, b| a["id"].as_str().cmp(&b["id"].as_str()));
        root["coverage_counts"]["anchored_references"] = Value::Null;
        root["systems"] = phases;
        root["dataset_system_join"] = json!(links);
        Ok(json!([root, repeats]))
    }

    pub fn compare(mut self, sample: &[u8], reference: &crate::release::ReleaseInfo, approval: &str) -> Res<Value> {
        let baseline = self.lens()?;
        let subject = json!({"kind":SELECTOR, "reference_release_sha256":reference.envelope,
            "reference_context_sha256":reference.context, "projection":baseline});
        pass(hash(&serde_json::to_vec(&subject).map_err(|_|"selector-encoding")?) == approval,
             "selector-not-independently-approved")?;
        self.systems = std::str::from_utf8(sample).map_err(|_|"selector-utf8")?
            .parse().map_err(|_|"selector-toml")?;
        pass(self.lens()? == baseline, "selector-drift")?;
        Ok(json!({"verdict":"pass-scoped-comparison", "fresh_registry_sites":1,
            "owner":PHASE, "edge":EDGE, "dataset":"kernel.director", "read":"dp@now",
            "resolver_registry_guards":["P1.combat.mob","P1.combat.projectiles"],
            "not_covered":"resolver code, unselected row content, scheduling, other sites or whole-file approval"}))
    }
}
