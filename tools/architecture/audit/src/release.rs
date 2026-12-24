//! Independently pinned release envelope and current-context expectation.
use crate::fence::*;
use serde_json::{Value, json};
use std::path::Path;
pub const RELEASE: &str = "anti-vs-architecture-proof-pack-r2";
pub const CONTEXT: &str = "anti-vs-current-projection-r2";
pub const MAX_RELEASE: usize = 32_000;
const SCOPED_RELEASE: &str = "anti-vs-combat-420-scoped-release-v1";
const SCOPED_TRUST: &str = "externally-reviewed-combat-420-scoped";
#[derive(Copy, Clone, Debug, Eq, PartialEq)]
pub enum Scope {
    FxStock,
    FxDemo,
    Combat,
}
impl Scope {
    pub fn parse(s: &str) -> Res<Self> {
        match s {
            "fx-stock" => Ok(Self::FxStock),
            "fx-synthetic" => Ok(Self::FxDemo),
            "combat-grade" => Ok(Self::Combat),
            _ => Err("unknown-scope"),
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::FxStock => "fx-stock",
            Self::FxDemo => "fx-synthetic",
            Self::Combat => "combat-grade",
        }
    }
    fn trust(self) -> &'static str {
        match self {
            Self::FxDemo => "scratch-demonstration",
            _ => "reviewed-stock-projection",
        }
    }
    pub fn lane(self) -> &'static str {
        if self == Self::Combat { "combat" } else { "fx" }
    }
}
pub struct ReleaseInfo {
    pub context: String,
    pub envelope: String,
    pub scope: Scope,
    pub scoped: bool,
}
fn context(v: &Value) -> Res<String> {
    keys(
        v,
        &[
            "kind",
            "source_snapshot_sha256",
            "map_sha256",
            "cargo_lock_sha256",
            "graph_projection_sha256",
            "registry_pair",
        ],
    )?;
    keys(&v["registry_pair"], &["data_sha256", "systems_sha256"])?;
    pass(v["kind"] == CONTEXT, "context-kind")?;
    for k in [
        "source_snapshot_sha256",
        "map_sha256",
        "cargo_lock_sha256",
        "graph_projection_sha256",
    ] {
        pass(pin(st(&v[k])?), "context-sha")?;
    }
    for k in ["data_sha256", "systems_sha256"] {
        pass(pin(st(&v["registry_pair"][k])?), "context-sha")?;
    }
    Ok(hash(&serde_json::to_vec(v).map_err(|_| "context-json")?))
}
fn scoped_context(v: &Value) -> Res<String> {
    keys(v, &["kind", "scope_subject_sha256", "input_sha256_by_path", "map_sha256",
              "cargo_lock_sha256", "graph_projection_sha256", "registry_pair"])?;
    let i = &v["input_sha256_by_path"];
    let inputs = object(i)?;
    let pair = &v["registry_pair"];
    keys(pair, &["data_sha256", "systems_sha256"])?;
    pass(v["kind"] == COMBAT_SCOPE_KIND && inputs.len() == 16, "scoped-context-shape")?;
    for h in inputs.values() { pass(pin(st(h)?), "scoped-named-input-sha")?; }
    let subject = json!({"kind": COMBAT_SCOPE_KIND, "input_sha256_by_path": i});
    let sha = hash(&serde_json::to_vec(&subject).map_err(|_| "scoped-context-json")?);
    pass(v["scope_subject_sha256"] == sha
        && i["docs/DOD_SOA_ECS_INVENTORY.md"] == v["map_sha256"]
        && i["Cargo.lock"] == v["cargo_lock_sha256"]
        && i["docs/architecture/data.toml"] == pair["data_sha256"]
        && i["docs/architecture/systems.toml"] == pair["systems_sha256"]
        && i["sim/Cargo.toml"] == BOSS_SIM && i["src/ecs/table.rs"] == BOSS_TABLE
        && i["src/ecs/bosses.rs"] == BOSS_BOSSES && i["src/ecs/boss_schema_audit.rs"] == BOSS_SCHEMA
        && pin(st(&v["graph_projection_sha256"])?), "scoped-subject-or-boss-mix")?;
    Ok(hash(&serde_json::to_vec(v).map_err(|_| "scoped-context-json")?))
}
fn validate_envelope(v: &Value, want_context: &str, scope: Scope) -> Res<(String, bool)> {
    keys(
        v,
        &[
            "kind",
            "scope",
            "trust",
            "policy_sha256",
            "context",
            "context_sha256",
            "reviewed_ingress",
        ],
    )?;
    let scoped = v["kind"] == SCOPED_RELEASE;
    pass(scoped || v["kind"] == RELEASE, "release-kind")?;
    pass(v["scope"] == scope.label() &&
        if scoped { scope == Scope::Combat && v["trust"] == SCOPED_TRUST }
        else { v["trust"] == scope.trust() }, "release-scope-or-trust")?;
    let ph = st(&v["policy_sha256"])?;
    pass(pin(ph), "release-policy-sha")?;
    let c = if scoped { scoped_context(&v["context"])? } else { context(&v["context"])? };
    pass(
        pin(want_context) && c == v["context_sha256"],
        "invalid-current-context",
    )?;
    // Refuse even an intact approved pack when it is stale against the caller's
    // separately authorized snapshot expectation, BEFORE opening the source policy.
    pass(c == want_context, "stale-context")?;
    let i = &v["reviewed_ingress"];
    keys(
        i,
        &[
            "upstream_archive_sha256",
            "upstream_independent_sha256",
            "upstream_pilot_seal_sha256",
            "policy_of_capped_inputs_sha256",
            "classification",
        ],
    )?;
    pass(
        i["classification"] == "reviewed-capsules-only"
            && i["policy_of_capped_inputs_sha256"] == ph,
        "release-ingress-class",
    )?;
    for k in [
        "upstream_archive_sha256",
        "upstream_independent_sha256",
        "upstream_pilot_seal_sha256",
    ] {
        pass(pin(st(&i[k])?), "release-ingress-sha")?;
    }
    Ok((ph.to_owned(), scoped))
}
pub fn open(
    root: &Path,
    scope: Scope,
    want_release: &str,
    want_context: &str,
) -> Res<(Bundle, ReleaseInfo)> {
    open_verified(root, Envelope::Standalone(scope), want_release, want_context)
}

pub fn open_selector_reference(
    root: &Path,
    want_release: &str,
    want_context: &str,
) -> Res<(Bundle, ReleaseInfo)> {
    open_verified(root, Envelope::SelectorReference, want_release, want_context)
}

enum Envelope {
    Standalone(Scope),
    SelectorReference,
}

fn open_verified(
    root: &Path,
    input: Envelope,
    want_release: &str,
    want_context: &str,
) -> Res<(Bundle, ReleaseInfo)> {
    pass(
        pin(want_release) && pin(want_context),
        "expected-release-and-current-context-shas",
    )?;
    let r = local_root(root)?;
    const STANDARD: &str = "pack-release.json";
    const REFERENCE: &str = "selector-reference-release.json";
    // Never let an ambiguous pack fall back to the historical-only route.
    let absent = |name: &str| std::fs::symlink_metadata(r.join(name))
        .is_err_and(|e| e.kind() == std::io::ErrorKind::NotFound);
    let (scope, file) = match input {
        Envelope::Standalone(s) => {
            pass(absent(REFERENCE) && absent("current-systems.toml"), "mixed-selector-pack")?;
            (s, STANDARD)
        }
        Envelope::SelectorReference => {
            pass(absent(STANDARD), "mixed-selector-pack")?;
            (Scope::Combat, REFERENCE)
        }
    };
    let bs = limited(&r, file, MAX_RELEASE)?;
    pass(hash(&bs) == want_release, "release-sha")?;
    let v = canonical_json(&bs, "release-invalid-json")?;
    let (ph, scoped) = validate_envelope(&v, want_context, scope)?;
    pass(file != REFERENCE || scoped, "selector-needs-scoped-reference")?;
    let b = Bundle::validate_policy(r, &ph, scoped)?;
    let c = &v["context"];
    let key = if scoped { "scope_subject_sha256" } else { "source_snapshot_sha256" };
    pass(b.policy[key] == c[key], "release-policy-snapshot-or-scoped-subject")?;
    if scoped { b.scoped_input_matches(&c["input_sha256_by_path"])?; }
    for (path, sha) in [
        ("metadata/Cargo.lock", &c["cargo_lock_sha256"]),
        ("metadata/graph.json", &c["graph_projection_sha256"]),
        (
            "metadata/docs/architecture/data.toml",
            &c["registry_pair"]["data_sha256"],
        ),
        (
            "metadata/docs/architecture/systems.toml",
            &c["registry_pair"]["systems_sha256"],
        ),
    ] {
        pass(
            b.asset_pin(path) == Some(st(sha)?),
            "release-mixed-registry-or-graph",
        )?;
    }
    Ok((
        b,
        ReleaseInfo {
            context: want_context.into(),
            envelope: want_release.into(),
            scope,
            scoped,
        },
    ))
}
pub fn receipt(r: &ReleaseInfo) -> Value {
    let mut value = json!({"release_sha256":r.envelope,"expected_context_sha256":r.context,
       "scope":r.scope.label(),"trust":r.scope.trust(),"freshness":"compared against separately supplied reviewed local expected context; not a live scan"});
    if r.scoped {
        value["trust"] = json!(SCOPED_TRUST);
        value["subject_kind"] = json!(COMBAT_SCOPE_KIND);
        value["freshness"] = json!("independently pinned exact named Combat subject, not a whole-project snapshot");
    }
    value
}
#[cfg(test)]
mod tests {
    use super::*;
    fn envelope(scope: Scope) -> Value {
        let h = "a".repeat(64);
        let c = json!({"kind":CONTEXT,"source_snapshot_sha256":h,"map_sha256":h,"cargo_lock_sha256":h,
           "graph_projection_sha256":h,"registry_pair":{"data_sha256":h,"systems_sha256":h}});
        json!({"kind":RELEASE,"scope":scope.label(),"trust":scope.trust(),"policy_sha256":h,
            "context_sha256":context(&c).unwrap(),"context":c,"reviewed_ingress":{
                "upstream_archive_sha256":h,"upstream_independent_sha256":h,"upstream_pilot_seal_sha256":h,
                "policy_of_capped_inputs_sha256":h,"classification":"reviewed-capsules-only"}})
    }
    #[test]
    fn exact_context_opens_release_header() {
        let p = envelope(Scope::FxStock);
        assert!(
            validate_envelope(&p, p["context_sha256"].as_str().unwrap(), Scope::FxStock).is_ok()
        );
    }
    #[test]
    fn stale_intact_release_denied() {
        let p = envelope(Scope::FxStock);
        assert_eq!(
            validate_envelope(&p, &"b".repeat(64), Scope::FxStock),
            Err("stale-context")
        );
    }
    #[test]
    fn synthetic_cannot_satisfy_stock() {
        let p = envelope(Scope::FxDemo);
        assert_eq!(
            validate_envelope(&p, p["context_sha256"].as_str().unwrap(), Scope::FxStock),
            Err("release-scope-or-trust")
        );
    }
    #[test]
    fn mixed_ingress_refused() {
        let mut p = envelope(Scope::Combat);
        p["reviewed_ingress"]["policy_of_capped_inputs_sha256"] = json!("b".repeat(64));
        assert_eq!(
            validate_envelope(&p, p["context_sha256"].as_str().unwrap(), Scope::Combat),
            Err("release-ingress-class")
        );
    }
    #[test]
    fn undeclared_scope_denied() {
        assert_eq!(Scope::parse("all"), Err("unknown-scope"));
    }
}
