use super::{caller_files, impact_val};
use serde_json::Value;
use std::path::{Path, PathBuf};

#[path = "reexports_fallback.rs"]
mod fallback;

fn fixture(name: &str) -> PathBuf {
    no_mistakes_invocation::RepoPath::resolve_os_path(
        Path::new(env!("CARGO_MANIFEST_DIR")),
        &format!("../../fixtures/symbols/{name}"),
    )
}

fn has_export(report: &Value, file: &str, symbol: &str, kind: &str) -> bool {
    report["exports"].as_array().is_some_and(|rows| {
        rows.iter()
            .any(|row| row["file"] == file && row["symbol"] == symbol && row["kind"] == kind)
    })
}

fn has_caller(report: &Value, file: &str, depth: u64) -> bool {
    report["productionCallers"].as_array().is_some_and(|rows| {
        rows.iter()
            .any(|row| row["file"] == file && row["depth"] == depth)
    })
}

#[test]
fn rust_mounted_crate_qualified_reexports_and_target_roots() {
    let root = fixture("rust-mounted-reexports");
    let water = impact_val(&root, "src/shaded/root.rs", "water");
    for (file, symbol, kind) in [
        ("src/shaded/root.rs", "water", "function"),
        ("src/alternate.rs", "mist", "re-export"),
        ("src/alternate.rs", "rain", "re-export"),
        ("src/relay.rs", "storm", "re-export"),
        ("src/bin/tool.rs", "lib_rain", "re-export"),
    ] {
        assert!(
            has_export(&water, file, symbol, kind),
            "missing export {file}#{symbol}: {water}"
        );
    }
    for (file, depth) in [
        ("src/alternate.rs", 1),
        ("src/bin/tool.rs", 2),
        ("src/garden.rs", 2),
        ("src/relay.rs", 2),
        ("src/bin_caller.rs", 3),
    ] {
        assert!(
            has_caller(&water, file, depth),
            "missing caller {file} at depth {depth}: {water}"
        );
    }

    let water_twin = impact_val(&root, "src/twin.rs", "water");
    assert_eq!(water_twin["exports"].as_array().unwrap().len(), 1);
    assert!(has_export(&water_twin, "src/twin.rs", "water", "function"));
    assert!(caller_files(&water_twin["productionCallers"]).is_empty());

    let spark = impact_val(&root, "src/bin_helper.rs", "spark");
    assert!(has_export(&spark, "src/bin_helper.rs", "spark", "function"));
    assert!(has_export(
        &spark,
        "src/bin/tool.rs",
        "bin_spark",
        "re-export"
    ));
    assert!(has_caller(&spark, "src/bin/tool.rs", 1));
    assert!(has_caller(&spark, "src/bin_caller.rs", 2));

    let spark_twin = impact_val(&root, "src/bin_twin.rs", "spark");
    assert_eq!(spark_twin["exports"].as_array().unwrap().len(), 1);
    assert!(has_export(
        &spark_twin,
        "src/bin_twin.rs",
        "spark",
        "function"
    ));
    assert!(caller_files(&spark_twin["productionCallers"]).is_empty());
}

#[test]
fn rust_absolute_reexports_respect_edition_standalone_and_workspace() {
    let app2021 = fixture("rust-absolute-reexports/app2021");
    let local_bud = impact_val(&app2021, "src/seed.rs", "bud");
    assert_eq!(local_bud["exports"].as_array().unwrap().len(), 1);
    assert!(has_export(&local_bud, "src/seed.rs", "bud", "function"));
    assert!(!has_export(&local_bud, "src/lib.rs", "bud", "re-export"));

    let local_leaf = impact_val(&app2021, "src/seed.rs", "leaf");
    assert!(has_export(
        &local_leaf,
        "src/lib.rs",
        "local_leaf",
        "re-export"
    ));
    assert!(has_caller(&local_leaf, "src/lib.rs", 1));
    assert!(has_caller(&local_leaf, "src/consumer.rs", 2));

    let ws = fixture("rust-absolute-reexports");
    let ws_bud = impact_val(&ws, "seed/src/lib.rs", "bud");
    assert!(has_export(&ws_bud, "seed/src/lib.rs", "bud", "function"));
    assert!(has_export(
        &ws_bud,
        "app2021/src/lib.rs",
        "bud",
        "re-export"
    ));
    assert!(has_export(
        &ws_bud,
        "app2015_ext/src/lib.rs",
        "ext_legacy_bud",
        "re-export"
    ));
    assert!(!has_export(
        &ws_bud,
        "app2015/src/lib.rs",
        "legacy_local_bud",
        "re-export"
    ));
    let ws_bud_callers = caller_files(&ws_bud["productionCallers"]);
    for expected in [
        "app2021/src/lib.rs",
        "app2021/src/consumer.rs",
        "app2015_ext/src/lib.rs",
        "app2015_ext/src/consumer.rs",
    ] {
        assert!(
            ws_bud_callers.contains(&expected),
            "missing caller {expected}: {ws_bud}"
        );
    }
    assert!(!ws_bud_callers.contains(&"app2015/src/consumer.rs"));

    let ws_petal = impact_val(&ws, "seed/src/lib.rs", "petal");
    assert!(has_export(
        &ws_petal,
        "app2015/src/lib.rs",
        "legacy_dep_petal",
        "re-export"
    ));
    assert!(has_export(
        &ws_petal,
        "app2021/src/lib.rs",
        "ext_petal",
        "re-export"
    ));
    let ws_petal_callers = caller_files(&ws_petal["productionCallers"]);
    assert!(ws_petal_callers.contains(&"app2015/src/consumer.rs"));
    assert!(ws_petal_callers.contains(&"app2021/src/consumer.rs"));

    let legacy_bud = impact_val(&ws, "app2015/src/seed.rs", "bud");
    assert!(has_export(
        &legacy_bud,
        "app2015/src/lib.rs",
        "legacy_local_bud",
        "re-export"
    ));
    assert!(has_caller(&legacy_bud, "app2015/src/lib.rs", 1));
    assert!(has_caller(&legacy_bud, "app2015/src/consumer.rs", 2));
}

#[test]
fn rust_raw_identifier_reexport_preserves_spelling_for_callers() {
    let root = fixture("rust-raw-reexport");
    let report = impact_val(&root, "src/implementation.rs", "work");
    assert!(has_export(&report, "src/lib.rs", "r#type", "re-export"));
    assert!(has_caller(&report, "src/lib.rs", 1));
    assert!(has_caller(&report, "src/caller.rs", 2));

    let raw_orig = impact_val(&root, "src/implementation.rs", "r#match");
    assert!(has_export(
        &raw_orig,
        "src/lib.rs",
        "run_match",
        "re-export"
    ));
    assert!(has_caller(&raw_orig, "src/lib.rs", 1));
    assert!(has_caller(&raw_orig, "src/caller.rs", 2));
}

#[test]
fn rust_value_and_module_share_a_name() {
    let root = fixture("rust-value-prefix");
    for name in ["shade", "tint"] {
        let report = impact_val(&root, "src/tint.rs", name);
        assert!(
            has_export(&report, "src/lib.rs", name, "re-export"),
            "{report}"
        );
        assert!(
            caller_files(&report["productionCallers"]).contains(&"src/usage.rs"),
            "{report}"
        );
    }
}
