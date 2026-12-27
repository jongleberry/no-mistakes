use super::{PathBuf, RULE};

#[test]
fn follows_only_called_workspace_exports_at_the_runner_entry() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/codebase-analysis/thistle-runtime-calls")
        .canonicalize()
        .unwrap();
    let cases = [
        ".no-mistakes",
        "mocked",
        "mixed",
        "alias",
        "uncalled",
        "quiet",
        "barrel",
        "scanner",
        "inherited",
        "callback",
        "wrapper",
        "nested",
        "across",
        "bypass",
        "chain",
        "external",
        "discovered",
        "bridged",
        "indirect",
        "keep",
        "preset",
        "inactive",
        "share",
        "sharedlive",
        "stale",
        "live",
        "prebound",
        "active",
        "harmless",
        "constructor",
        "namespace",
        "forwarded",
        "ignored",
        "default",
    ]
    .map(|name| (name, root.clone(), root.join(format!("{name}.yml"))));
    let results = crate::check_json_snapshot::assert_saved_fixture_report(
        "thistle_runtime_calls",
        &cases,
        &[],
        &["--only", RULE],
    );
    let rows = results[".no-mistakes"]["report"]["rules"]
        .as_array()
        .unwrap();
    assert_eq!(rows.len(), 1, "{results}");
    assert_eq!(rows[0]["file"], "packages/sprig/index.js");
    assert_eq!(rows[0]["line"], 2);
    for (case, file, line) in [
        ("scanner", "packages/sprig/index.js", 4),
        ("inherited", "packages/sprig/index.js", 5),
        ("barrel", "sweep.ts", 2),
        ("callback", "sweep.ts", 2),
        ("wrapper", "sweep.ts", 2),
        ("nested", "sweep.ts", 2),
        ("across", "sweep.ts", 2),
        ("bypass", "sweep.ts", 2),
        ("chain", "sweep.ts", 2),
        ("discovered", "sweep.ts", 2),
        ("bridged", "sweep.ts", 2),
        ("indirect", "sweep.ts", 2),
        ("sharedlive", "sweep.ts", 2),
        ("live", "packages/sprig/index.js", 23),
        ("prebound", "sweep.ts", 2),
        ("active", "packages/sprig/index.js", 2),
        ("constructor", "sweep.ts", 2),
        ("namespace", "sweep.ts", 2),
        ("forwarded", "sweep.ts", 2),
    ] {
        let rows = results[case]["report"]["rules"].as_array().unwrap();
        assert_eq!(rows.len(), 1, "{results}");
        assert_eq!(rows[0]["file"], file);
        assert_eq!(rows[0]["line"], line);
    }
    assert_eq!(
        results["default"]["report"]["advisories"],
        serde_json::json!([])
    );
    assert_eq!(results["default"]["exitCode"], 0);
    let external = results["external"]["report"]["advisories"]
        .as_array()
        .unwrap();
    assert_eq!(external.len(), 1);
    assert_eq!(external[0]["file"], "packages/sprig/index.js");
    for case in [
        "keep", "preset", "inactive", "share", "stale", "mocked", "mixed", "alias", "uncalled",
        "quiet", "ignored", "harmless",
    ] {
        assert_eq!(results[case]["exitCode"], 0, "{results}");
    }
}

#[test]
fn harmless_calls_preserve_external_and_alternative_callbacks_on_load() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/codebase-analysis/thistle-runtime-calls/on-load")
        .canonicalize()
        .unwrap();
    let cases = ["control", "redirected"]
        .map(|name| (name, root.clone(), root.join(format!("{name}.yml"))));
    let results = crate::check_json_snapshot::assert_saved_fixture_report(
        "thistle_runtime_calls_on_load",
        &cases,
        &[],
        &["--only", RULE],
    );
    assert_eq!(results["redirected"], results["control"]);
    let report = &results["redirected"]["report"];
    let advisories = report["advisories"].as_array().unwrap();
    assert_eq!(advisories.len(), 1);
    assert_eq!(advisories[0]["file"], "packages/sprig/index.js");
    assert_eq!(advisories[0]["line"], 3);
    let scans = report["rules"].as_array().unwrap();
    assert_eq!(scans.len(), 2);
    for (scan, line) in scans.iter().zip([2, 3]) {
        assert_eq!(scan["file"], "packages/sprig/tasks.js");
        assert_eq!(scan["line"], line);
    }
}

#[test]
fn follows_only_active_independent_and_upstream_callback_inputs() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/codebase-analysis/thistle-runtime-inputs")
        .canonicalize()
        .unwrap();
    let cases = [
        "bypass", "safe", "upstream", "mocked", "alias", "start", "unused", "setup", "forward",
        "clean",
    ]
    .map(|name| (name, root.clone(), root.join(format!("{name}.yml"))));
    let results = crate::check_json_snapshot::assert_saved_fixture_report(
        "thistle_runtime_inputs",
        &cases,
        &[],
        &["--only", RULE],
    );
    for case in ["safe", "mocked", "alias", "unused", "clean"] {
        assert_eq!(results[case]["exitCode"], 0, "{results}");
    }
    for case in ["upstream", "bypass", "start", "setup", "forward"] {
        let report = &results[case]["report"];
        let rows = report["rules"].as_array().unwrap();
        assert_eq!(rows.len(), 1, "{results}");
        assert_eq!(rows[0]["target"], "live repository scan");
        assert_eq!(
            rows[0]["file"],
            if case == "start" {
                "packages/sprig/index.js"
            } else {
                "sweep.ts"
            }
        );
    }
}
