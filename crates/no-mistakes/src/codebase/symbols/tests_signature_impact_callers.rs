#[test]
fn signature_impact_tracks_local_object_annotations_without_shadowed_types() {
    let out = run_capture(impact_file_args("plum/fruit.ts", "Plum", Format::Json));
    let report: serde_json::Value = serde_json::from_str(&out).unwrap();
    let callers = report["productionCallers"].as_array().unwrap();
    assert_eq!(callers.len(), 1, "{out}");
    assert_eq!(callers[0]["file"], "plum/use.ts");
}

#[test]
fn signature_impact_includes_namespace_private_callers() {
    let out = run_capture(impact_args("parseDate", Format::Json));
    let v: serde_json::Value = serde_json::from_str(&out).unwrap();

    assert!(v["productionCallers"].as_array().unwrap().iter().any(|entry| {
        entry["file"] == "private-namespace-caller-with-export.mts"
            && entry.get("symbol").is_none()
    }));
}

#[test]
fn signature_impact_suggests_recovered_private_test_callers() {
    let out = run_capture(impact_args("parseDate", Format::Json));
    let v: serde_json::Value = serde_json::from_str(&out).unwrap();

    assert!(v["testCallers"].as_array().unwrap().iter().any(|entry| {
        entry["file"] == "private-caller-with-export.test.mts" && entry.get("symbol").is_none()
    }));
    assert!(v["suggestedTests"].as_array().unwrap().iter().any(|entry| {
        entry["file"] == "private-caller-with-export.test.mts"
    }));
    for entry in v["warnings"].as_array().unwrap() {
        assert_ne!(entry["type"], "no-suggested-tests");
    }
}

#[cfg(unix)]
#[test]
fn signature_impact_remaps_scoped_alias_callers_to_the_symlink_namespace() {
    let root = crate::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/tsconfig/symlink-workspace/link"),
    );
    let mut args = args_for(&root, vec!["src/symbol-target.ts"], Format::Json);
    args.mode = SymbolsMode::SignatureImpact;
    args.symbol = Some("linkedSymbol".to_string());

    let output = run_capture(args);
    let report: serde_json::Value = serde_json::from_str(&output).unwrap();

    assert!(report["productionCallers"]
        .as_array()
        .unwrap()
        .iter()
        .any(|entry| {
            entry["file"] == "src/symbol-hidden-client.ts"
                && entry["symbol"] == "executeWithoutVisibleTarget"
        }), "{report:#?}");
}

#[test]
fn signature_impact_suggests_tests_for_recovered_production_callers() {
    let out = run_capture(impact_args("parseDate", Format::Json));
    let v: serde_json::Value = serde_json::from_str(&out).unwrap();

    assert!(v["suggestedTests"].as_array().unwrap().iter().any(|entry| {
        entry["file"] == "private-barrel-caller-with-export.test.mts"
    }));
}

#[test]
fn signature_impact_ignores_import_only_files_without_symbol_usage() {
    let out = run_capture(impact_args("parseDate", Format::Json));
    let v: serde_json::Value = serde_json::from_str(&out).unwrap();

    assert!(v["affectedImports"].as_array().unwrap().iter().any(|file| file == "unused-import.mts"));
    assert!(!v["productionCallers"].as_array().unwrap().iter().any(|entry| {
        entry["file"] == "unused-import.mts" && entry.get("symbol").is_none()
    }));
    assert!(!v["productionCallers"].as_array().unwrap().iter().any(|entry| {
        entry["file"] == "dynamic-import-wrapper-consumer.mts" && entry.get("symbol").is_none()
    }));
}

#[test]
fn signature_impact_keeps_require_file_callers() {
    let out = run_capture(impact_args("parseDate", Format::Json));
    let v: serde_json::Value = serde_json::from_str(&out).unwrap();

    assert!(v["productionCallers"].as_array().unwrap().iter().any(|entry| {
        entry["file"] == "require-caller.mts" && entry.get("symbol").is_none()
    }));
    assert!(v["productionCallers"].as_array().unwrap().iter().any(|entry| {
        entry["file"] == "require-barrel-caller.mts" && entry.get("symbol").is_none()
    }));
    assert!(v["productionCallers"].as_array().unwrap().iter().any(|entry| {
        entry["file"] == "require-alias-caller.mts" && entry.get("symbol").is_none()
    }));
}

#[test]
fn signature_impact_recovers_workspace_import_private_callers() {
    let out = run_capture(impact_args("parseDate", Format::Json));
    let v: serde_json::Value = serde_json::from_str(&out).unwrap();

    assert!(v["productionCallers"].as_array().unwrap().iter().any(|entry| {
        entry["file"] == "workspace-private-caller.mts" && entry.get("symbol").is_none()
    }));
    assert!(!v["productionCallers"].as_array().unwrap().iter().any(|entry| {
        entry["file"] == "workspace-format-only-caller.mts"
    }));
}

#[test]
fn signature_impact_does_not_reclassify_excluded_tests_as_production() {
    let mut args = impact_args("parseDate", Format::Json);
    args.config = Some(PathBuf::from("exclude-other-test.no-mistakes.yml"));
    let out = run_capture(args);
    let v: serde_json::Value = serde_json::from_str(&out).unwrap();

    for entry in v["productionCallers"].as_array().unwrap() {
        assert_ne!(entry["file"], "excluded-private-caller.test.mts");
    }
    for entry in v["testCallers"].as_array().unwrap() {
        assert_ne!(entry["file"], "excluded-private-caller.test.mts");
    }
}

#[test]
fn signature_impact_keeps_imported_type_arguments_but_not_shadowed_parameters() {
    let out = run_capture(impact_file_args("berry/fruit.ts", "Berry", Format::Json));
    let report: serde_json::Value = serde_json::from_str(&out).unwrap();
    let callers = report["productionCallers"].as_array().unwrap();
    assert_eq!(callers.len(), 1, "{out}");
    assert_eq!(callers[0]["file"], "berry/check.ts");
}

#[test]
fn signature_impact_separates_additional_imports() {
    let root = crate::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/codebase-analysis/signature-affected-imports/fixture"),
    );
    let mut args = args_for(&root, vec!["palette.ts"], Format::Json);
    args.mode = SymbolsMode::SignatureImpact;
    args.symbol = Some("Hue".to_string());
    let out = run_capture(args);
    let report: serde_json::Value = serde_json::from_str(&out).unwrap();
    assert_eq!(
        report["affectedImports"],
        serde_json::json!(["legend.ts", "unused.test.ts"]),
        "{out}"
    );
    assert_eq!(report["productionCallers"].as_array().unwrap().len(), 1);
    assert_eq!(report["productionCallers"][0]["file"], "paint.ts");
    assert_eq!(report["testCallers"], serde_json::json!([]));
}
