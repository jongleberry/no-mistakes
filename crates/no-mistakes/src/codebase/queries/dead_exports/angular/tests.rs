use super::super::{compute_with_config, DeadExportsArgs, DeadExportsReport};
use std::path::PathBuf;

fn retained_fixture(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/retained-exports")
        .join(name)
}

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

fn compute(args: &DeadExportsArgs) -> anyhow::Result<DeadExportsReport> {
    compute_with_config(args, None)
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
fn angular_json_server_and_ssr_entrypoints_retain_only_cli_exports() {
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

    let ssr = compute(&angular_args("angular-manifest", "src/server.ts", &[])).unwrap();
    assert!(ssr.any_dead);
    let handler = ssr.results.iter().find(|r| r.name == "reqHandler").unwrap();
    assert_eq!(handler.reason, Some("angular-server"));
    assert!(!handler.dead());
    let default_row = ssr
        .results
        .iter()
        .find(|r| r.name == "unusedDefault")
        .unwrap();
    assert!(default_row.dead());
    let helper = ssr
        .results
        .iter()
        .find(|r| r.name == "unusedHelper")
        .unwrap();
    assert!(helper.dead());

    let explicit_handler = compute(&angular_args(
        "angular-manifest",
        "src/server.ts",
        &["reqHandler"],
    ))
    .unwrap();
    assert!(!explicit_handler.any_dead);
    assert_eq!(explicit_handler.results[0].reason, Some("angular-server"));
}

#[test]
fn angular_jsonc_comments_and_trailing_commas_keep_dead_exports_dead() {
    let report = compute(&angular_args(
        "angular-manifest-jsonc",
        "src/config/env.prod.ts",
        &[],
    ))
    .unwrap();
    assert!(!report.diagnostics.is_partial());
    assert!(report.any_dead);
    let api_base = report.results.iter().find(|r| r.name == "apiBase").unwrap();
    assert!(api_base.referenced);
    assert_eq!(api_base.importer_count, 1);
    assert_eq!(api_base.reason, Some("angular-file-replacement"));
    let unused = report
        .results
        .iter()
        .find(|r| r.name == "unusedFlag")
        .unwrap();
    assert!(unused.dead());
    assert!(!unused.uncertain);

    assert_eq!(
        crate::codebase::angular_workspace::parse::parse_jsonc("// comment only\n"),
        Err("empty document".to_string())
    );
}

#[test]
fn nx_project_json_replaces_across_workspace_libs_and_ignores_non_angular_executors() {
    let report = compute(&angular_args(
        "angular-manifest-nx",
        "libs/adapters/src/index.prod.ts",
        &[],
    ))
    .unwrap();
    assert!(report.any_dead);
    let row = report.results.iter().find(|r| r.name == "adapter").unwrap();
    assert!(row.referenced);
    assert_eq!(row.importer_count, 1);
    assert_eq!(row.reason, Some("angular-file-replacement"));
    let dead = report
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
fn nx_and_nrwl_angular_executors_follow_schema_options() {
    for (file, live_name) in [
        ("libs/store-env/src/index.prod.ts", "apiUrl"),
        ("libs/admin-env/src/index.prod.ts", "adminMode"),
        ("libs/wb-env/src/index.prod.ts", "wbMode"),
        ("libs/legacy-env/src/index.prod.ts", "legacyFlag"),
    ] {
        let report = compute(&angular_args("angular-manifest-nx", file, &[])).unwrap();
        assert!(!report.diagnostics.is_partial(), "{file}");
        let live = report.results.iter().find(|r| r.name == live_name).unwrap();
        assert!(live.referenced, "{file}:{live_name}");
        assert_eq!(live.importer_count, 1, "{file}:{live_name}");
        assert_eq!(live.reason, Some("angular-file-replacement"), "{file}");
    }

    let store_entry = compute(&angular_args(
        "angular-manifest-nx",
        "apps/storefront/src/entry.server.ts",
        &[],
    ))
    .unwrap();
    assert!(store_entry.any_dead);
    assert_eq!(
        store_entry
            .results
            .iter()
            .find(|r| r.name == "renderStorefront")
            .unwrap()
            .reason,
        Some("angular-server")
    );
    assert!(store_entry
        .results
        .iter()
        .find(|r| r.name == "unusedEntry")
        .unwrap()
        .dead());

    let store_ssr = compute(&angular_args(
        "angular-manifest-nx",
        "apps/storefront/src/server.ts",
        &[],
    ))
    .unwrap();
    assert!(store_ssr.any_dead);
    assert_eq!(
        store_ssr
            .results
            .iter()
            .find(|r| r.name == "reqHandler")
            .unwrap()
            .reason,
        Some("angular-server")
    );
    assert!(store_ssr
        .results
        .iter()
        .find(|r| r.name == "unusedServerDefault")
        .unwrap()
        .dead());
    assert!(store_ssr
        .results
        .iter()
        .find(|r| r.name == "unusedServerHelper")
        .unwrap()
        .dead());

    let admin_server = compute(&angular_args(
        "angular-manifest-nx",
        "apps/admin/src/server.ts",
        &[],
    ))
    .unwrap();
    assert!(admin_server.any_dead);
    assert_eq!(
        admin_server
            .results
            .iter()
            .find(|r| r.name == "AdminServer")
            .unwrap()
            .reason,
        Some("angular-server")
    );
    assert!(admin_server
        .results
        .iter()
        .find(|r| r.name == "unusedAdminServerHelper")
        .unwrap()
        .dead());

    let pack_ignored = compute(&angular_args(
        "angular-manifest-nx",
        "libs/ignored-pack/src/index.prod.ts",
        &[],
    ))
    .unwrap();
    assert!(pack_ignored.any_dead);
    assert!(pack_ignored.results[0].dead());
}

#[test]
fn ssr_entry_only_retains_named_value_req_handler() {
    use crate::codebase::ts_symbols::{Export, ExportKind};

    let manifest = super::AngularManifest {
        server_entry: false,
        ssr_entry: true,
        replaced_files: Vec::new(),
        malformed_manifests: Vec::new(),
    };
    let make = |name: &str, kind: ExportKind, is_type_only: bool| Export {
        name: name.to_string(),
        local: None,
        kind,
        line: 1,
        is_type_only,
        is_require: false,
    };
    assert_eq!(
        super::server_contract(&manifest, &make("reqHandler", ExportKind::Const, false)),
        Some("angular-server")
    );
    assert_eq!(
        super::server_contract(&manifest, &make("reqHandler", ExportKind::Default, false)),
        None
    );
    assert_eq!(
        super::server_contract(&manifest, &make("reqHandler", ExportKind::Const, true)),
        None
    );
    assert_eq!(
        super::server_contract(&manifest, &make("default", ExportKind::Default, false)),
        None
    );
}

#[test]
fn malformed_angular_json_only_marks_files_under_its_folder() {
    let inside = compute(&angular_args(
        "angular-manifest-malformed",
        "apps/web/src/config/runtime.prod.ts",
        &[],
    ))
    .unwrap();
    assert!(!inside.any_dead);
    assert!(inside.diagnostics.is_partial());
    assert!(inside.results[0].uncertain);
    let json = serde_json::to_value(&inside).unwrap();
    let files = json["incompleteFiles"].as_array().unwrap();
    assert!(files
        .iter()
        .any(|entry| entry["file"] == "apps/web/angular.json" && entry["reason"] == "parse-error"));

    let nx_inside = compute(&angular_args(
        "angular-manifest-malformed",
        "apps/broken-nx/src/entry.ts",
        &[],
    ))
    .unwrap();
    assert!(!nx_inside.any_dead);
    assert!(nx_inside.diagnostics.is_partial());
    assert!(nx_inside.results[0].uncertain);
    let nx_json = serde_json::to_value(&nx_inside).unwrap();
    let nx_files = nx_json["incompleteFiles"].as_array().unwrap();
    assert!(nx_files
        .iter()
        .any(|entry| entry["file"] == "apps/broken-nx/project.json"
            && entry["reason"] == "parse-error"));
    assert!(!nx_files
        .iter()
        .any(|entry| entry["file"] == "apps/web/angular.json"));

    let outside = compute(&angular_args(
        "angular-manifest-malformed",
        "services/api/src/unused.ts",
        &[],
    ))
    .unwrap();
    assert!(outside.any_dead);
    assert!(!outside.diagnostics.is_partial());
    assert!(!outside.results[0].uncertain);
    assert!(outside.results[0].dead());
}

#[cfg(unix)]
fn assert_with_unreadable(fixture: &str, manifest_rel: &str, check: impl FnOnce(PathBuf)) {
    use std::os::unix::fs::PermissionsExt;

    let copy = crate::test_support::materialize_saved_fixture(&retained_fixture(fixture));
    let root = copy.path().canonicalize().unwrap();
    let manifest = root.join(manifest_rel);
    std::fs::set_permissions(&manifest, std::fs::Permissions::from_mode(0o000)).unwrap();
    if std::fs::read(&manifest).is_ok() {
        std::fs::set_permissions(&manifest, std::fs::Permissions::from_mode(0o644)).unwrap();
        return;
    }
    let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| check(root)));
    std::fs::set_permissions(&manifest, std::fs::Permissions::from_mode(0o644)).unwrap();
    if let Err(payload) = outcome {
        std::panic::resume_unwind(payload);
    }
}

#[cfg(unix)]
#[test]
fn unreadable_project_json_and_angular_json_mark_only_files_under_their_folder() {
    let query = |root: &PathBuf, file: &str| {
        compute(&DeadExportsArgs {
            file: PathBuf::from(file),
            names: Vec::new(),
            root: Some(root.clone()),
            tsconfig: None,
            format: None,
            json: false,
        })
        .unwrap()
    };
    assert_with_unreadable(
        "angular-manifest-nx",
        "apps/storefront/project.json",
        |root| {
            let inside = query(&root, "apps/storefront/src/server.ts");
            assert!(!inside.any_dead);
            assert!(inside.diagnostics.is_partial());
            assert!(inside.results.iter().all(|row| row.uncertain));
            let json = serde_json::to_value(&inside).unwrap();
            let files = json["incompleteFiles"].as_array().unwrap();
            assert!(files.iter().any(|entry| {
                entry["file"] == "apps/storefront/project.json"
                    && entry["reason"] == "operational-error"
            }));

            let outside = query(&root, "libs/other/src/index.prod.ts");
            assert!(outside.any_dead);
            assert!(!outside.diagnostics.is_partial());
            assert!(!outside.results[0].uncertain);
        },
    );
    assert_with_unreadable("angular-manifest", "angular.json", |root| {
        let inside = query(&root, "src/config/runtime.prod.ts");
        assert!(!inside.any_dead);
        assert!(inside.diagnostics.is_partial());
        assert!(inside.results[0].uncertain);
        let json = serde_json::to_value(&inside).unwrap();
        let files = json["incompleteFiles"].as_array().unwrap();
        assert!(files.iter().any(|entry| {
            entry["file"] == "angular.json" && entry["reason"] == "operational-error"
        }));
    });
}
