//! Offline isolated source/registry verifier. No checkout discovery, no default scope.
mod facts;
mod fence;
mod graph;
mod registry;
mod release;
mod worldfx;
use fence::*;
use serde_json::{Value, json};
use std::{ffi::OsString, path::Path};
fn run(a: Vec<OsString>) -> Res<(i32, Value)> {
    if a.get(2).is_some_and(|s| s == registry::SELECTOR) {
        pass(a.len() == 13 && a[0] == "verify" && a[1] == "--scope" && a[3] == "--pack"
            && a[5] == "--expect-release" && a[7] == "--expect-context"
            && a[9] == "--expect-selector" && a[11] == "--expect-current-systems",
            "usage-selector-reference-and-current-sample")?;
        let arg = |i: usize| a[i].to_str().filter(|x| pin(x)).ok_or("selector-required-sha");
        let (release, context, approval, current) = (arg(6)?, arg(8)?, arg(10)?, arg(12)?);
        let root = local_root(Path::new(&a[4]))?;
        let (p, reference) = release::open_selector_reference(&root, release, context)?;
        let sample = limited(&root, "current-systems.toml", 3_000_000)?;
        pass(hash(&sample) == current, "selector-current-sample")?;
        let graph = graph::check(&p, "combat")?;
        let source = facts::combat(&p)?;
        let registry = registry::Catalog::new(&p)?.compare(&sample, &reference, approval)?;
        return Ok((0, json!({
            "scope":registry::SELECTOR, "reference_release_sha256":release,
            "reference_context_sha256":context, "approved_selector_sha256":approval,
            "reference_systems_sha256":p.asset_pin("metadata/docs/architecture/systems.toml"),
            "current_systems_sample_sha256":current, "current_systems_whole_file_approved":false,
            "fresh_ast":source,
            "graph_static":graph, "registry":registry,
            "freshness":"pack comparison only; not a live scan or a renewed reference release",
            "whole_123_ready":false,"new_ledger_credits":0,"historical_runs_repeated":false,
            "compiler_matrix_ran":false
        })));
    }
    if a.get(2).is_some_and(|s| s == "fx-registry-review") {
        pass(a.len()==11 && a[0]=="verify" && a[1]=="--scope" && a[3]=="--pack" &&
             a[5]=="--expect-release" && a[7]=="--expect-context" && a[9]=="--expect-authority",
             "usage-explicit-worldfx-pack-release-context-authority")?;
        return Ok((0,worldfx::verify(Path::new(&a[4]),
            a[6].to_str().ok_or("worldfx-release-utf8")?,
            a[8].to_str().ok_or("worldfx-context-utf8")?,
            a[10].to_str().ok_or("worldfx-authority-utf8")?)?));
    }
    pass(
        a.len() == 9
            && a[0] == "verify"
            && a[1] == "--scope"
            && a[3] == "--pack"
            && a[5] == "--expect-release"
            && a[7] == "--expect-context",
        "usage-explicit-finite-scope-pack-release-context",
    )?;
    let scope = release::Scope::parse(a[2].to_str().ok_or("scope-utf8")?)?;
    let release_sha = a[6].to_str().ok_or("required-release-sha")?;
    let expected = a[8].to_str().ok_or("required-current-context-sha")?;
    let (p, proof) = release::open(Path::new(&a[4]), scope, release_sha, expected)?;
    let lane = scope.lane();
    let static_scope = graph::check(&p, lane)?;
    let cat = registry::Catalog::new(&p)?;
    let (code, source, state) = if scope == release::Scope::Combat {
        let facts = facts::combat(&p)?;
        let status = cat.combat()?;
        (0, facts, status)
    } else {
        let f = facts::fx(&p)?;
        let demo = scope == release::Scope::FxDemo;
        let reg = cat.fx(&p, &f.expected, demo)?;
        (if demo { 0 } else { 1 }, f.scope, reg)
    };
    Ok((
        code,
        json!({"policy_sha256":p.manifest,"admitted_release":release::receipt(&proof),
      "scope":scope.label(),"fresh_ast":source,"registry":state,"graph_static":static_scope,
      "fixtures":"hash-only; no bodies parsed","opaque":"declarations only; files not opened",
      "whole_123_ready":false,"new_ledger_credits":0,"historical_runs_repeated":false,"compiler_matrix_ran":false}),
    ))
}
fn main() {
    match run(std::env::args_os().skip(1).collect()) {
        Ok((code, j)) => {
            println!("{j}");
            std::process::exit(code);
        }
        Err(e) => {
            eprintln!("{}", json!({"deny":e,"new_ledger_credits":0}));
            std::process::exit(2);
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn no_implicit_scan() {
        assert_eq!(
            run(vec![]),
            Err("usage-explicit-finite-scope-pack-release-context")
        );
    }
    #[test]
    fn absent_current_snap_rejected_before_read() {
        let a = [
            "verify",
            "--scope",
            "combat-grade",
            "--pack",
            "never-open-this",
            "--expect-release",
            "xx",
            "--expect-context",
            "yy",
        ];
        assert_eq!(
            run(a.into_iter().map(OsString::from).collect()),
            Err("expected-release-and-current-context-shas")
        );
    }
}
