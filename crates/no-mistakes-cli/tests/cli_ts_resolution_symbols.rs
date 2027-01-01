use crate::common::{fixture, run, stdout};
use serde_json::Value;

fn run_json(args: &[&str]) -> (i32, Value) {
    let mut full = vec!["--lock-timeout", "0"];
    full.extend_from_slice(args);
    let output = run(&full);
    let code = output.status.code().unwrap_or(-1);
    let out = stdout(&output);
    let parsed: Value = serde_json::from_str(&out).unwrap_or_else(|err| {
        panic!(
            "invalid JSON ({err}) for args {args:?}\nstdout: {out}\nstderr: {}",
            String::from_utf8_lossy(&output.stderr)
        );
    });
    (code, parsed)
}

fn fixture_path(name: &str) -> std::path::PathBuf {
    fixture(name)
}

fn find_import<'a>(report: &'a Value, specifier: &str) -> &'a Value {
    report["imports"]
        .as_array()
        .unwrap()
        .iter()
        .find(|row| row["specifier"] == specifier)
        .unwrap_or_else(|| panic!("missing import row for {specifier}: {report}"))
}

fn find_export<'a>(report: &'a Value, name: &str) -> &'a Value {
    report["exports"]
        .as_array()
        .unwrap()
        .iter()
        .find(|row| row["name"] == name)
        .unwrap_or_else(|| panic!("missing export row for {name}: {report}"))
}

#[test]
fn root_package_imports_and_self_referencing_exports() {
    let root = fixture_path("ts-root-package-imports");
    let root_s = root.to_str().unwrap();
    let query = |command, file| run_json(&[command, "--root", root_s, file, "--format", "json"]);
    let (code, report) = query("resolve-check", "src/entry.ts");
    assert_eq!(code, 1);
    assert_eq!(report["allResolve"], false);

    assert_eq!(find_import(&report, "#utils/helper")["status"], "resolved");
    assert_eq!(
        find_import(&report, "#utils/helper")["resolved"],
        "src/utils/helper.ts"
    );
    assert_eq!(find_import(&report, "#ext")["status"], "external");
    assert_eq!(find_import(&report, "#missing")["status"], "unresolved");
    assert_eq!(find_import(&report, "single-pkg")["status"], "resolved");
    assert_eq!(
        find_import(&report, "single-pkg")["resolved"],
        "src/index.ts"
    );
    assert_eq!(find_import(&report, "single-pkg/sub")["status"], "resolved");
    assert_eq!(
        find_import(&report, "single-pkg/sub")["resolved"],
        "src/sub.ts"
    );
    assert_eq!(
        find_import(&report, "single-pkg/missing")["status"],
        "unresolved"
    );

    let (dep_code, dep) = query("dependents", "src/utils/helper.ts");
    assert_eq!(dep_code, 0);
    assert!(
        dep["files"]
            .as_array()
            .unwrap()
            .iter()
            .map(|f| f["path"].as_str().unwrap())
            .any(|path| path == "src/entry.ts"),
        "{dep}"
    );

    let (code, report) = query("resolve-check", "src/query.ts");
    assert_eq!(code, 1);
    assert_eq!(
        find_import(&report, "#local?raw")["resolved"],
        "src/local.ts"
    );
    assert_eq!(
        find_import(&report, "#local?custom")["resolved"],
        "src/sub.ts"
    );
    assert_eq!(
        find_import(&report, "#utils/helper?raw")["resolved"],
        "src/utils/helper.ts"
    );
    assert_eq!(find_import(&report, "#missing?raw")["status"], "unresolved");
    assert_eq!(find_import(&report, "#foo/a?raw")["resolved"], "a.mjs");
    let (_, raw) = query("dependents", "a.mjs");
    assert_eq!(raw["files"][0]["path"], "src/query.ts");
    let (_, local) = query("dependents", "src/local.ts");
    assert_eq!(local["files"][0]["path"], "src/query.ts");

    // Counter-fixture: package with name + main but NO exports/imports must not self-resolve.
    let no_exp = fixture_path("ts-root-package-no-exports");
    let (ne_code, ne_report) = run_json(&[
        "resolve-check",
        "--root",
        no_exp.to_str().unwrap(),
        "src/entry.ts",
        "--format",
        "json",
    ]);
    assert_eq!(ne_code, 0);
    assert_eq!(
        find_import(&ne_report, "no-exports-pkg")["status"],
        "external"
    );

    // Monorepo parity: root resolves its own #root and mono-root/root plus workspace @mono/app,
    // while packages/app does NOT resolve root's private #root or mono-root/root.
    let mono = fixture_path("ts-root-package-monorepo-parity");
    let mono_s = mono.to_str().unwrap();
    let (mr_code, mr_report) = run_json(&[
        "resolve-check",
        "--root",
        mono_s,
        "src/entry.ts",
        "--format",
        "json",
    ]);
    assert_eq!(mr_code, 0);
    assert_eq!(find_import(&mr_report, "#root")["resolved"], "src/root.ts");
    assert_eq!(
        find_import(&mr_report, "mono-root/root")["resolved"],
        "src/root.ts"
    );
    assert_eq!(
        find_import(&mr_report, "@mono/app")["resolved"],
        "packages/app/src/index.ts"
    );

    let (exit_status, analysis_result) = run_json(&[
        "resolve-check",
        "--root",
        mono_s,
        "packages/app/src/index.ts",
        "--format",
        "json",
    ]);
    assert_eq!(exit_status, 0);
    assert_eq!(find_import(&analysis_result, "#root")["status"], "external");
    assert_eq!(
        find_import(&analysis_result, "mono-root/root")["status"],
        "external"
    );
}

#[test]
fn jsconfig_aliases_and_tsconfig_precedence_parity() {
    let root = fixture_path("ts-jsconfig-aliases");
    let root_s = root.to_str().unwrap();
    let (code, report) = run_json(&[
        "resolve-check",
        "--root",
        root_s,
        "src/app.js",
        "--format",
        "json",
    ]);
    assert_eq!(code, 0);
    assert_eq!(find_import(&report, "@/util")["status"], "resolved");
    assert_eq!(find_import(&report, "@/util")["resolved"], "src/util.js");

    let (dep_code, dep) = run_json(&[
        "dependents",
        "--root",
        root_s,
        "src/util.js",
        "--format",
        "json",
    ]);
    assert_eq!(dep_code, 0);
    let paths: Vec<&str> = dep["files"]
        .as_array()
        .unwrap()
        .iter()
        .map(|f| f["path"].as_str().unwrap())
        .collect();
    assert!(paths.contains(&"src/app.js"), "{dep}");
    assert!(paths.contains(&"src/barrel.js"), "{dep}");
    assert_eq!(dep["tsconfig_provenance"][0]["config"], "jsconfig.json");

    let (exp_code, exp) = run_json(&[
        "exports-of",
        "--root",
        root_s,
        "src/barrel.js",
        "--no-importers",
        "--format",
        "json",
    ]);
    assert_eq!(exp_code, 0);
    assert_eq!(find_export(&exp, "greet")["resolved"], "src/util.js");

    // Counter-fixture + parity: tsconfig.json wins over sibling jsconfig.json.
    let shadowed = fixture_path("ts-jsconfig-shadowed-by-tsconfig");
    let s_str = shadowed.to_str().unwrap();
    let (sc, sr) = run_json(&[
        "resolve-check",
        "--root",
        s_str,
        "ts-src/entry.ts",
        "--format",
        "json",
    ]);
    assert_eq!(sc, 0);
    assert_eq!(find_import(&sr, "@/util")["resolved"], "ts-src/util.ts");
    let (_, sd) = run_json(&[
        "dependents",
        "--root",
        s_str,
        "ts-src/util.ts",
        "--format",
        "json",
    ]);
    assert_eq!(sd["tsconfig_provenance"][0]["config"], "tsconfig.json");
}

#[test]
fn query_suffixes_and_aliased_assets_resolve_with_counter_cases() {
    let root = fixture_path("ts-query-suffix-imports");
    let root_s = root.to_str().unwrap();
    let (code, report) = run_json(&[
        "resolve-check",
        "--root",
        root_s,
        "src/entry.ts",
        "--format",
        "json",
    ]);
    assert_eq!(code, 1);
    for (spec, expected) in [
        ("./styles.css?inline", "src/styles.css"),
        ("./shader.glsl?raw", "src/shader.glsl"),
        ("@/assets/font.woff2?url", "src/assets/font.woff2"),
        ("./worker.ts?worker", "src/worker.ts"),
        ("./schema.sql?raw", "src/schema.sql"),
        ("./query.graphql?raw", "src/query.graphql"),
        ("./config.yaml?raw", "src/config.yaml"),
        ("./doc.mdx#section", "src/doc.mdx"),
        ("@/util", "src/util.ts"),
        ("#local/util", "src/util.ts"),
    ] {
        let row = find_import(&report, spec);
        assert_eq!(row["status"], "resolved", "{spec}: {row}");
        assert_eq!(row["resolved"], expected, "{spec}: {row}");
    }
    assert_eq!(
        find_import(&report, "./missing.css?inline")["status"],
        "unresolved"
    );
    assert_eq!(
        find_import(&report, "@/missing.woff2?url")["status"],
        "unresolved"
    );

    let (_, dep) = run_json(&[
        "dependents",
        "--root",
        root_s,
        "src/assets/font.woff2",
        "--format",
        "json",
    ]);
    assert!(
        dep["files"]
            .as_array()
            .unwrap()
            .iter()
            .map(|f| f["path"].as_str().unwrap())
            .any(|path| path == "src/entry.ts"),
        "aliased asset import missing from dependents: {dep}"
    );
}

#[test]
fn cjs_namespace_overloads_and_shadowed_symbols() {
    let root = fixture_path("ts-cjs-namespace-symbols");
    let root_s = root.to_str().unwrap();
    let (code, syms) = run_json(&[
        "symbols",
        "--root",
        root_s,
        "--include",
        "both",
        "cjs-obj.js",
        "cjs-default.js",
        "ns-and-overloads.ts",
        "ambient.d.ts",
        "legacy.ts",
        "--format",
        "json",
    ]);
    assert_eq!(code, 0);
    let files = syms["files"].as_array().unwrap();
    let file_by = |name: &str| files.iter().find(|f| f["path"] == name).unwrap();

    let cjs_obj = file_by("cjs-obj.js");
    let cjs_exports: Vec<&str> = cjs_obj["exports"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| e["name"].as_str().unwrap())
        .collect();
    assert_eq!(cjs_exports, vec!["usedFn", "deadConst", "aliased"]);
    assert!(!cjs_exports.contains(&"droppedBefore"));
    assert!(!cjs_exports.contains(&"droppedAfter"));
    assert!(!cjs_exports.contains(&"__esModule"));
    assert_eq!(
        file_by("cjs-default.js")["exports"][0]["name"],
        "DefaultClass"
    );

    let ns_exports = file_by("ns-and-overloads.ts")["exports"]
        .as_array()
        .unwrap();
    assert!(ns_exports.iter().any(|e| e["name"] == "Api"));
    assert_eq!(
        ns_exports
            .iter()
            .filter(|e| e["name"] == "overloaded")
            .count(),
        1
    );
    assert_eq!(ns_exports.iter().filter(|e| e["name"] == "Dual").count(), 2);
    assert_eq!(
        file_by("ambient.d.ts")["exports"].as_array().unwrap().len(),
        1
    );
    assert_eq!(file_by("legacy.ts")["exports"][0]["name"], "LegacyExport");
    assert_eq!(
        file_by("legacy.ts")["imports"][0]["source"],
        "./cjs-default"
    );

    let (dead_code, dead) = run_json(&[
        "dead-exports",
        "--root",
        root_s,
        "cjs-obj.js",
        "--format",
        "json",
    ]);
    assert_eq!(dead_code, 1);
    assert_eq!(dead["anyDead"], true);
    let results = dead["results"].as_array().unwrap();
    assert_eq!(
        results.iter().find(|r| r["name"] == "usedFn").unwrap()["referenced"],
        true
    );
    assert_eq!(
        results.iter().find(|r| r["name"] == "deadConst").unwrap()["referenced"],
        false
    );

    // Counter-fixture: shadowed exports/module/require and internal import-equals.
    let shadowed = fixture_path("ts-cjs-shadowed");
    let (sc, sr) = run_json(&[
        "symbols",
        "--root",
        shadowed.to_str().unwrap(),
        "--include",
        "both",
        "shadowed.ts",
        "--format",
        "json",
    ]);
    assert_eq!(sc, 0);
    let f = &sr["files"][0];
    assert!(f.get("imports").is_none());
    let exp_names: Vec<&str> = f["exports"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| e["name"].as_str().unwrap())
        .collect();
    assert_eq!(exp_names, vec!["r", "aliasValue"]);
}

#[test]
fn exports_of_resolves_workspace_and_hash_reexports_with_parity() {
    let root = fixture_path("ts-workspace-reexport-exports-of");
    assert!(!root.join("tsconfig.json").exists());
    let root_s = root.to_str().unwrap();
    for extra in [&[][..], &["--no-importers"][..]] {
        let mut args = vec!["exports-of", "--root", root_s, "packages/app/src/barrel.ts"];
        args.extend_from_slice(extra);
        args.extend_from_slice(&["--format", "json"]);
        let (code, report) = run_json(&args);
        assert_eq!(code, 0);
        assert_eq!(
            find_export(&report, "libMain")["resolved"],
            "packages/lib/src/index.ts"
        );
        assert_eq!(
            find_export(&report, "libSub")["resolved"],
            "packages/lib/src/sub.ts"
        );
        assert_eq!(
            find_export(&report, "localHelper")["resolved"],
            "packages/app/src/helper.ts"
        );
        assert_eq!(
            find_export(&report, "LibType")["resolved"],
            "packages/lib/src/types.ts"
        );
        assert!(find_export(&report, "x").get("resolved").is_none());
        assert!(find_export(&report, "y").get("resolved").is_none());
        if extra.is_empty() {
            assert_eq!(
                find_export(&report, "libMain")["importers"],
                serde_json::json!(["packages/app/src/consumer.ts"])
            );
        }
    }
}

#[test]
fn cjs_reexports_resolve_require_condition_in_dual_package() {
    let root = fixture_path("ts-cjs-dual-reexport");
    assert!(!root.join("tsconfig.json").exists());
    let root_s = root.to_str().unwrap();
    for (file, export_name, expected) in [
        (
            "packages/app/src/cjs-named.cjs",
            "greet",
            "packages/dual/src/cjs.cjs",
        ),
        (
            "packages/app/src/cjs-star.cjs",
            "*",
            "packages/dual/src/cjs.cjs",
        ),
        (
            "packages/app/src/cjs-obj.cjs",
            "greet",
            "packages/dual/src/cjs.cjs",
        ),
        (
            "packages/app/src/ts-import-eq.cts",
            "dual",
            "packages/dual/src/cjs.cjs",
        ),
        (
            "packages/app/src/esm-reexport.mts",
            "greet",
            "packages/dual/src/esm.mts",
        ),
    ] {
        let (code, report) = run_json(&[
            "exports-of",
            "--root",
            root_s,
            file,
            "--no-importers",
            "--format",
            "json",
        ]);
        assert_eq!(code, 0, "{file}: {report}");
        assert_eq!(
            find_export(&report, export_name)["resolved"],
            expected,
            "{file}: {report}"
        );
    }
    for (target, expected) in [
        (
            "packages/dual/src/cjs.cjs",
            serde_json::json!([
                "packages/app/src/cjs-named.cjs",
                "packages/app/src/cjs-obj.cjs",
                "packages/app/src/cjs-star.cjs",
                "packages/app/src/ts-import-eq.cts",
            ]),
        ),
        (
            "packages/dual/src/esm.mts",
            serde_json::json!(["packages/app/src/esm-reexport.mts"]),
        ),
    ] {
        let (code, imp) = run_json(&["importers", "--root", root_s, target, "--format", "json"]);
        assert_eq!(code, 0, "{target}: {imp}");
        assert_eq!(imp["directImporters"], expected, "{target}: {imp}");
    }
}

#[path = "cli_ts_resolution_symbols/caller_paths.rs"]
mod caller_paths;
