//! Two reachable declaration paths only. The archived projection is not a native run.
use crate::fence::*;
use serde_json::{Value, json};
use std::collections::BTreeSet;
use toml_edit::DocumentMut;
pub fn toml(p: &Bundle, f: &str, kind: &str) -> Res<DocumentMut> {
    let b = p.asset(f, kind)?;
    std::str::from_utf8(&b)
        .map_err(|_| "toml-utf8")?
        .parse()
        .map_err(|_| "toml-parse")
}
fn feature(p: &toml_edit::Item, w: &[&str]) -> bool {
    p.as_array()
        .is_some_and(|a| a.iter().map(|t| t.as_str()).eq(w.iter().copied().map(Some)))
}
fn enabled(p: &Bundle, cap: &str, scope: &str, name: &str) -> Res<()> {
    let f = syn::parse_file(&p.source(cap, scope)?).map_err(|_| "module-declaration-parse")?;
    pass(
        f.attrs.is_empty() && f.items.len() == 1,
        "unexpected-module-items",
    )?;
    let syn::Item::Mod(m) = &f.items[0] else {
        return Err("unrecognized-module-declaration");
    };
    pass(
        m.ident == name && m.content.is_none() && m.semi.is_some(),
        "module-identity",
    )?;
    // Selected paths use ordinary Rust resolution. An alternate path or cfg
    // must be admitted by a separate reviewed implementation, not ignored.
    pass(m.attrs.is_empty(), "module-attr-needs-proof")
}
pub fn check(p: &Bundle, scope: &str) -> Res<Value> {
    let a = toml(p, "metadata/Cargo.toml", "cargo")?;
    let s = toml(p, "metadata/sim/Cargo.toml", "cargo")?;
    let l = toml(p, "metadata/Cargo.lock", "cargo")?;
    pass(
        a["package"]["name"].as_str() == Some("Anti_VS")
            && s["package"]["name"].as_str() == Some("anti_vs_sim")
            && s["lib"]["path"].as_str() == Some("../src/simulation_lib.rs")
            && a["dependencies"]["anti_vs_sim"]["path"].as_str() == Some("sim")
            && feature(&a["workspace"]["members"], &["sim"]),
        "cargo-target-relationship",
    )?;
    pass(
        feature(&a["features"]["default"], &["iroh-net"])
            && feature(
                &a["features"]["iroh-net"],
                &["dep:iroh", "dep:tokio", "dep:bytes"],
            )
            && feature(&a["features"]["qa-panel"], &[])
            && !a.as_table().contains_key("bin"),
        "cargo-default-feature-shape",
    )?;
    pass(
        l["version"].as_integer() == Some(4)
            && l["package"].as_array_of_tables().is_some_and(|z| {
                ["Anti_VS", "anti_vs_sim"]
                    .iter()
                    .all(|k| z.iter().filter(|t| t["name"].as_str() == Some(k)).count() == 1)
            }),
        "cargo-lock-package",
    )?;
    let g = p.json("metadata/graph.json", "graph")?;
    keys(
        &g,
        &[
            "historical_graph_receipt",
            "source_roles",
            "approved_module_pairs",
            "source_hashes",
            "leaf_contexts",
            "feature_cases",
            "legacy_scope",
        ],
    )?;
    pass(
        pin(st(&g["historical_graph_receipt"])?),
        "historical-graph-receipt",
    )?;
    let app = ["src/main.rs", "src/render/mod.rs", "src/render/renderer.rs"];
    let sim = [
        "src/simulation_lib.rs",
        "src/ecs/mod.rs",
        "src/ecs/systems/mod.rs",
        "src/ecs/systems/combat.rs",
    ];
    let appm = ["Anti_VS", "Anti_VS::render", "Anti_VS::render::renderer"];
    let simm = [
        "anti_vs_sim",
        "anti_vs_sim::ecs",
        "anti_vs_sim::ecs::systems",
        "anti_vs_sim::ecs::systems::combat",
    ];
    let actual = app
        .iter()
        .zip(appm.iter())
        .chain(sim.iter().zip(simm.iter()))
        .map(|(a, b)| json!([b, a]))
        .collect::<Vec<_>>();
    pass(
        g["approved_module_pairs"] == json!(actual),
        "unregistered-module-path",
    )?;
    for (x, id) in app
        .iter()
        .zip(appm.iter())
        .chain(sim.iter().zip(simm.iter()))
    {
        pass(
            g["source_roles"][*x] == *id && pin(st(&g["source_hashes"][*x])?),
            "module-owner-or-source-provenance",
        )?;
    }
    let (decls, leaf, pkg, target) = if scope == "fx" {
        (
            vec![("app-render", "render"), ("render-mod", "renderer")],
            app[2],
            "Anti_VS",
            "bin",
        )
    } else {
        (
            vec![
                ("sim-ecs", "ecs"),
                ("ecs-systems", "systems"),
                ("systems-combat", "combat"),
            ],
            sim[3],
            "anti_vs_sim",
            "lib",
        )
    };
    let (path, owner) = if scope == "fx" {
        ("fx-body", app[2])
    } else {
        ("combat-init", sim[3])
    };
    for (cap, n) in decls {
        let f = st(&p.policy["sources"][cap]["source"])?;
        pass(
            p.policy["sources"][cap]["full_sha256"] == g["source_hashes"][f],
            "mixed-module-source-hash",
        )?;
        enabled(p, cap, scope, n)?;
    }
    pass(
        p.policy["sources"][path]["full_sha256"] == g["source_hashes"][owner],
        "mixed-module-leaf-hash",
    )?;
    let possible = arr(&g["leaf_contexts"][leaf])?;
    let mut required = BTreeSet::new();
    for os in ["linux64-gnu", "win64-msvc"] {
        for app_case in ["app-standard", "app-plain-lan"] {
            let q = &g["feature_cases"][format!("{os}|{app_case}")];
            let normal = if app_case == "app-standard" {
                json!(["default", "iroh-net"])
            } else {
                json!([])
            };
            pass(
                q["Anti_VS"] == normal && q["anti_vs_sim"] == json!([]),
                "unsupported-ordinary-cfg",
            )?;
            for mode in ["debug-assertions", "no-debug-assertions"] {
                required.insert(format!(
                    "{os}|{app_case}|{pkg}|{pkg}|{target}|{mode}|ordinary"
                ));
            }
        }
    }
    let got = possible.iter().map(st).collect::<Res<Vec<_>>>()?;
    let set = got.iter().map(|x| x.to_string()).collect::<BTreeSet<_>>();
    pass(
        got.len() == 8 && set == required,
        "unsupported-ordinary-cfg",
    )?;
    Ok(
        json!({"ordinary_static_cfg":set,"module_path":leaf,"evidence":"fresh selected module declarations and archived static projection; not cargo or native reachability"}),
    )
}
