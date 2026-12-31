use super::*;

fn angular_args(fixture: &str, file: &str, names: &[&str]) -> DeadExportsArgs {
    DeadExportsArgs {
        file: PathBuf::from(file),
        names: names.iter().map(|name| name.to_string()).collect(),
        root: Some(retained_fixture(fixture)),
        tsconfig: None,
        format: None,
        json: false,
    }
}

#[test]
fn angular_json_file_replacement_counts_replaced_importers_and_keeps_unused_dead() {
    let report = compute(&angular_args(
        "angular-manifest",
        "src/config/runtime.prod.ts",
        &[],
    ))
    .unwrap();
    assert!(report.any_dead);
    let runtime = report.results.iter().find(|r| r.name == "runtime").unwrap();
    assert!(runtime.referenced);
    assert_eq!(runtime.importer_count, 1);
    assert_eq!(runtime.reason, Some("angular-file-replacement"));
    let leftover = report
        .results
        .iter()
        .find(|r| r.name == "leftover")
        .unwrap();
    assert!(!leftover.referenced);
    assert_eq!(leftover.reason, None);

    let idle = compute(&angular_args(
        "angular-manifest",
        "src/config/idle.prod.ts",
        &[],
    ))
    .unwrap();
    assert!(idle.any_dead);
    assert!(!idle.results[0].referenced);
    assert_eq!(idle.results[0].reason, None);

    let err = compute(&angular_args(
        "angular-manifest",
        "src/config/runtime.prod.ts",
        &["missing"],
    ))
    .err()
    .unwrap();
    assert_eq!(
        err.to_string(),
        "src/config/runtime.prod.ts exports no `missing`"
    );
}

#[test]
fn angular_json_server_entrypoint_retains_default_only() {
    let report = compute(&angular_args(
        "angular-manifest",
        "src/entry.server.ts",
        &[],
    ))
    .unwrap();
    assert!(report.any_dead);
    let render = report.results.iter().find(|r| r.name == "render").unwrap();
    assert_eq!(render.reason, Some("angular-server"));
    assert!(!render.dead());
    let orphan = report.results.iter().find(|r| r.name == "orphan").unwrap();
    assert!(orphan.dead());

    let explicit = compute(&angular_args(
        "angular-manifest",
        "src/entry.server.ts",
        &["default"],
    ))
    .unwrap();
    assert!(!explicit.any_dead);
    assert_eq!(explicit.results[0].reason, Some("angular-server"));
}

#[test]
fn nx_project_json_replaces_across_workspace_libs_and_ignores_non_angular_executors() {
    let adapted = compute(&angular_args(
        "angular-manifest-nx",
        "libs/adapters/src/index.prod.ts",
        &[],
    ))
    .unwrap();
    assert!(adapted.any_dead);
    let adapter = adapted
        .results
        .iter()
        .find(|r| r.name == "adapter")
        .unwrap();
    assert!(adapter.referenced);
    assert_eq!(adapter.importer_count, 1);
    assert_eq!(adapter.reason, Some("angular-file-replacement"));
    let dead = adapted
        .results
        .iter()
        .find(|r| r.name == "deadAdapter")
        .unwrap();
    assert!(dead.dead());

    let server = compute(&angular_args(
        "angular-manifest-nx",
        "apps/portal/src/server.ts",
        &[],
    ))
    .unwrap();
    assert!(server.any_dead);
    let default = server
        .results
        .iter()
        .find(|r| r.name == "PortalServer")
        .unwrap();
    assert_eq!(default.reason, Some("angular-server"));
    assert!(!default.dead());
    let helper = server
        .results
        .iter()
        .find(|r| r.name == "unusedHelper")
        .unwrap();
    assert!(helper.dead());

    let ignored = compute(&angular_args(
        "angular-manifest-nx",
        "libs/other/src/index.prod.ts",
        &[],
    ))
    .unwrap();
    assert!(ignored.any_dead);
    assert!(ignored.results[0].dead());
}

#[test]
fn malformed_angular_json_marks_report_partial_and_exports_uncertain() {
    let report = compute(&angular_args(
        "angular-manifest-malformed",
        "src/config/runtime.prod.ts",
        &[],
    ))
    .unwrap();
    assert!(!report.any_dead);
    assert!(report.diagnostics.is_partial());
    assert!(report.results[0].uncertain);
    let json = serde_json::to_value(&report).unwrap();
    let files = json["incompleteFiles"].as_array().unwrap();
    assert!(files
        .iter()
        .any(|entry| entry["file"] == "angular.json" && entry["reason"] == "parse-error"));
}
