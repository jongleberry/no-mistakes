use super::super::tests::named_fixture;
use super::super::{
    batch_report_from_prepared_facts, compute_many, run_json, PreparedResolveCheckResolution,
    ResolveCheckArgs,
};
use super::{is_compiler_module_file, EmitOptions};
use crate::codebase::queries::shared::resolve_targets;
use crate::codebase::ts_source::facts::{collect_ts_facts, TsFactPlan};
use serde_json::{json, Value};
use std::path::PathBuf;

fn roles_root(subcase: &str) -> PathBuf {
    named_fixture("import-target-roles").join(subcase)
}

fn check_json(root: PathBuf, file: &str) -> Value {
    let args = ResolveCheckArgs {
        files: vec![PathBuf::from(file)],
        root: Some(root),
        tsconfig: None,
        format: None,
        json: true,
    };
    serde_json::from_str(&run_json(args).unwrap()).unwrap()
}

#[test]
fn conditional_declaration_split_labels_compiler_and_runtime_targets() {
    let report = check_json(roles_root("conditional-decl"), "main.js");
    assert_eq!(report["allResolve"], true);
    let row = &report["imports"][0];
    assert_eq!(row["resolved"], "run.js");
    assert_eq!(row["compilerTarget"], "api.d.ts");
    assert_eq!(row["runtimeTarget"], "run.js");
}

#[test]
fn conditional_source_split_labels_compiler_and_runtime_targets() {
    let report = check_json(roles_root("conditional-source"), "main.js");
    assert_eq!(report["allResolve"], true);
    let row = &report["imports"][0];
    assert_eq!(row["resolved"], "api.js");
    assert_eq!(row["compilerTarget"], "api.js");
    assert_eq!(row["runtimeTarget"], "run.js");
}

#[test]
fn bundler_assets_report_null_compiler_target_and_keep_resolved_files() {
    let report = check_json(roles_root("assets"), "main.ts");
    assert_eq!(report["allResolve"], true);
    let imports = report["imports"].as_array().unwrap();
    for (index, expected_resolved) in [(0, "example.js"), (1, "site.css"), (2, "site.css")] {
        let row = &imports[index];
        assert_eq!(row["resolved"], expected_resolved);
        assert!(
            row.get("compilerTarget").is_some_and(Value::is_null),
            "{row}"
        );
        assert!(row.get("runtimeTarget").is_none(), "{row}");
    }
    let data = &imports[3];
    assert_eq!(data["resolved"], "data.json");
    assert_eq!(data["compilerTarget"], "data.json");
    assert_eq!(data["runtimeTarget"], "data.json");
}

#[test]
fn sibling_declaration_labels_value_type_and_plain_imports() {
    let report = check_json(roles_root("sibling-decl"), "main.ts");
    assert_eq!(report["allResolve"], true);
    let imports = report["imports"].as_array().unwrap();
    assert_eq!(imports[0]["resolved"], "declruntime.js");
    assert_eq!(imports[0]["compilerTarget"], "declruntime.d.ts");
    assert_eq!(imports[0]["runtimeTarget"], "declruntime.js");

    assert_eq!(imports[1]["resolved"], "declruntime.d.ts");
    assert_eq!(imports[1]["compilerTarget"], "declruntime.d.ts");
    assert!(imports[1].get("runtimeTarget").is_none());

    assert_eq!(imports[2]["resolved"], "plain.js");
    assert_eq!(imports[2]["compilerTarget"], "plain.js");
    assert_eq!(imports[2]["runtimeTarget"], "plain.js");
}

#[test]
fn conditions_fixture_and_prepared_batch_agree_on_roles() {
    let root = named_fixture("workspace-main-field").join("conditions");
    let direct_args = ResolveCheckArgs {
        files: vec![PathBuf::from("main.ts"), PathBuf::from("runtime.cts")],
        root: Some(root.clone()),
        tsconfig: None,
        format: None,
        json: true,
    };
    let direct = serde_json::to_value(super::super::batch::batch_report(
        compute_many(&direct_args).unwrap(),
    ))
    .unwrap();
    let targets = resolve_targets(&direct_args.files, Some(&root), None).unwrap();
    let abs_paths: Vec<_> = targets.iter().map(|t| t.abs_file.clone()).collect();
    let facts = collect_ts_facts(
        &abs_paths,
        TsFactPlan {
            imports: true,
            erased_imports: true,
            resources: true,
            ..TsFactPlan::default()
        },
    );
    let prepared = batch_report_from_prepared_facts(
        &targets[0].root,
        abs_paths,
        &facts,
        PreparedResolveCheckResolution {
            visible: targets[0].visible_files(),
            source_store: &targets[0].sources,
            explicit_tsconfig: None,
            session: &targets[0].session,
            workspace: &targets[0].session.workspace(&targets[0].root),
        },
    )
    .unwrap();
    assert_eq!(serde_json::to_value(prepared).unwrap(), direct);
    let main_imports = direct["results"][0]["imports"].as_array().unwrap();
    assert_eq!(main_imports[0]["compilerTarget"], "packages/cedar/index.js");
    assert_eq!(main_imports[0]["runtimeTarget"], "packages/cedar/other.js");
    assert_eq!(main_imports[1]["compilerTarget"], "plain.ts");
    assert_eq!(main_imports[1]["runtimeTarget"], "sync.ts");
    assert_eq!(direct["results"][1]["imports"][0]["resolved"], "sync.ts");
    assert!(direct["results"][1]["imports"][0]
        .get("compilerTarget")
        .is_none());
    assert_eq!(
        direct["results"][1]["imports"][0]["runtimeTarget"],
        "sync.ts"
    );
}

#[test]
fn unconfigured_workspace_omits_compiler_target_and_keeps_runtime_target() {
    let report = check_json(named_fixture("package-redirects"), "packages/app/entry.ts");
    let row = report["imports"]
        .as_array()
        .unwrap()
        .iter()
        .find(|row| row["specifier"] == "#local/foo%20bar")
        .unwrap();
    assert_eq!(row["resolved"], "packages/app/src/foo bar.js");
    assert!(row.get("compilerTarget").is_none(), "{row}");
    assert_eq!(row["runtimeTarget"], "packages/app/src/foo bar.js");
    let external = report["imports"]
        .as_array()
        .unwrap()
        .iter()
        .find(|row| row["specifier"] == "#dep")
        .unwrap();
    assert_eq!(external["status"], json!("external"));
    assert!(external.get("compilerTarget").is_none());
    assert!(external.get("runtimeTarget").is_none());
}

#[test]
fn explicit_json_setting_overrides_bundler_default() {
    let path = roles_root("assets").join("data.json");
    let mut emit = EmitOptions::default();
    emit.read(&json!({"compilerOptions": {"moduleResolution": "bundler"}}));
    assert!(is_compiler_module_file(&path, &emit));
    let mut overrides = EmitOptions::default();
    overrides.read(&json!({"compilerOptions": {"resolveJsonModule": false}}));
    emit.overlay(overrides);
    assert!(!is_compiler_module_file(&path, &emit));
}

#[test]
fn missing_compiler_files_are_null_only_for_checked_imports() {
    let report = check_json(roles_root("missing"), "main.ts");
    let rows = report["imports"].as_array().unwrap();
    assert_eq!(rows.len(), 4);
    for row in &rows[..2] {
        assert_eq!(row["status"], "unresolved", "{report}");
        assert_eq!(row.get("compilerTarget"), Some(&Value::Null), "{row}");
    }
    for row in &rows[2..] {
        assert!(row.get("compilerTarget").is_none(), "{row}");
    }
}

#[test]
fn resolve_check_reads_referenced_owner_and_base_but_skips_unrelated_package() {
    let root = roles_root("scope");
    let observer = crate::diagnostics::InvocationObserver::new(true);
    let _guard = crate::diagnostics::InvocationGuard::install(observer.clone());
    let report = check_json(root.clone(), "packages/app/main.ts");
    let reads = observer.source_read_snapshot();
    for config in [
        "tsconfig.json",
        "config/tsconfig.app.json",
        "config/base.json",
    ] {
        assert_eq!(reads.get(&root.join(config)), Some(&1), "{reads:?}");
    }
    assert!(
        !reads.contains_key(&root.join("packages/other/tsconfig.json")),
        "{reads:?}"
    );
    assert_eq!(
        report["imports"][0]["compilerTarget"], "packages/app/data.json",
        "{report}"
    );
}

#[test]
fn resolve_check_keeps_distinct_owners_in_one_batch() {
    let root = roles_root("owner");
    let reports = compute_many(&ResolveCheckArgs {
        root: Some(root),
        files: vec!["nested/use.ts".into(), "nested/included.ts".into()],
        tsconfig: None,
        format: None,
        json: true,
    })
    .unwrap();
    let rows = serde_json::to_value(reports).unwrap();
    for report in rows.as_array().unwrap() {
        let included = report["file"] == "nested/included.ts";
        assert_eq!(
            report["imports"][0]["runtimeTarget"].is_string(),
            included,
            "{report}"
        );
        assert_eq!(
            report["imports"][1]["compilerTarget"].is_null(),
            included,
            "{report}"
        );
    }
    let single = check_json(roles_root("owner").join("nested"), "use.ts");
    assert_eq!(
        single["imports"][0]["runtimeTarget"], "model.ts",
        "{single}"
    );
}
