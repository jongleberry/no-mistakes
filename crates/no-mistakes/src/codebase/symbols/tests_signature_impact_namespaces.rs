#[test]
fn signature_impact_tracks_a_namespace_export_used_as_a_type_qualifier() {
    let out = run_capture(impact_file_args("shipping.ts", "Shipping", Format::Json));
    let report: serde_json::Value = serde_json::from_str(&out).unwrap();
    assert!(report["productionCallers"]
        .as_array()
        .unwrap()
        .iter()
        .any(|entry| entry["file"] == "order.ts"));
}

#[test]
fn signature_impact_recovers_namespace_reexport_private_callers() {
    let out = run_capture(impact_args("parseDate", Format::Json));
    let v: serde_json::Value = serde_json::from_str(&out).unwrap();

    assert!(v["exports"].as_array().unwrap().iter().any(|entry| {
        entry["file"] == "namespace-date-barrel.mts" && entry["symbol"] == "dates"
    }));
    assert!(v["exports"].as_array().unwrap().iter().any(|entry| {
        entry["file"] == "namespace-outer-through-reexport-date-barrel.mts"
            && entry["symbol"] == "dates"
    }));
    assert!(v["productionCallers"].as_array().unwrap().iter().any(|entry| {
        entry["file"] == "namespace-barrel-caller.mts" && entry.get("symbol").is_none()
    }));
    assert!(v["productionCallers"].as_array().unwrap().iter().any(|entry| {
        entry["file"] == "namespace-outer-through-reexport-caller.mts"
            && entry.get("symbol").is_none()
    }));
    assert!(!v["productionCallers"].as_array().unwrap().iter().any(|entry| {
        entry["file"] == "namespace-barrel-unused-caller.mts"
    }));
}

#[test]
fn signature_impact_recovers_default_namespace_private_callers() {
    let out = run_capture(impact_file_args("default-source.mts", "default", Format::Json));
    let v: serde_json::Value = serde_json::from_str(&out).unwrap();

    assert!(v["exports"].as_array().unwrap().iter().any(|entry| {
        entry["file"] == "namespace-default-source.mts" && entry["symbol"] == "dates"
    }));
    assert!(v["productionCallers"].as_array().unwrap().iter().any(|entry| {
        entry["file"] == "namespace-default-caller.mts" && entry.get("symbol").is_none()
    }));
}

#[test]
fn signature_impact_recovers_local_namespace_export_private_callers() {
    let out = run_capture(impact_args("parseDate", Format::Json));
    let v: serde_json::Value = serde_json::from_str(&out).unwrap();

    assert!(v["exports"].as_array().unwrap().iter().any(|entry| {
        entry["file"] == "namespace-local-date-barrel.mts" && entry["symbol"] == "dates"
    }));
    assert!(v["productionCallers"].as_array().unwrap().iter().any(|entry| {
        entry["file"] == "namespace-local-barrel-caller.mts" && entry.get("symbol").is_none()
    }));
    assert!(!v["productionCallers"].as_array().unwrap().iter().any(|entry| {
        entry["file"] == "namespace-local-barrel-unused-caller.mts"
    }));
}

#[test]
fn signature_impact_distinguishes_qualified_types_from_namespace_calls() {
    let report = |symbol| {
        let out = run_capture(impact_file_args("loom.ts", symbol, Format::Json));
        serde_json::from_str::<serde_json::Value>(&out).unwrap()
    };
    let weave = report("weave");
    let callers = weave["productionCallers"].as_array().unwrap();
    assert!(callers.iter().any(|entry| entry["file"] == "weaver.ts"));
    assert!(!callers.iter().any(|entry| entry["file"] == "cloth.ts"));
    assert!(report("Yarn")["productionCallers"]
        .as_array()
        .unwrap()
        .iter()
        .any(|entry| entry["file"] == "cloth.ts"));
}

#[test]
fn signature_impact_tracks_jsdoc_named_namespace_and_unqualified_imports() {
    let root = crate::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/codebase-analysis/jsdoc-imports/signature-impact"),
    );
    let report = |symbol: &str| {
        let mut args = args_for(&root, vec!["ledger.ts"], Format::Json);
        args.mode = SymbolsMode::SignatureImpact;
        args.symbol = Some(symbol.to_string());
        let out = run_capture(args);
        serde_json::from_str::<serde_json::Value>(&out).unwrap()
    };
    let files = |arr: &serde_json::Value| {
        let mut names: Vec<_> = arr
            .as_array()
            .unwrap()
            .iter()
            .map(|e| e["file"].as_str().unwrap().to_string())
            .collect();
        names.sort();
        names
    };

    let credit = report("Credit");
    assert_eq!(
        files(&credit["productionCallers"]),
        vec![
            "inline.js",
            "named-rest.js",
            "named.js",
            "namespace-jsdoc-forms.js",
            "namespace-rest-fn.js",
            "namespace-rest-space.js",
            "namespace-rest.js",
            "namespace-template.js",
            "namespace.js",
            "unqualified-typeof.js",
        ],
        "{credit:#}"
    );
    assert_eq!(
        files(&credit["testCallers"]),
        vec!["namespace.test.js"],
        "{credit:#}"
    );
    assert!(
        files(&credit["suggestedTests"]).contains(&"namespace.test.js".to_string()),
        "{credit:#}"
    );
    assert_eq!(
        credit["affectedImports"],
        serde_json::json!(["named-unused.js"]),
        "{credit:#}"
    );

    let other = report("Other");
    assert_eq!(
        files(&other["productionCallers"]),
        vec!["other-named.js", "other-namespace.js", "unqualified-typeof.js"],
        "{other:#}"
    );
    assert_eq!(other["testCallers"], serde_json::json!([]), "{other:#}");
    assert!(other.get("affectedImports").is_none(), "{other:#}");
}
