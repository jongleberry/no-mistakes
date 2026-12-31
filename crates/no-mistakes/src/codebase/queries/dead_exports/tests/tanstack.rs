// no-mistakes-disable-file test-correspondence: child module of dead_exports/tests.rs
use super::*;

fn retained_fixture(name: &str) -> PathBuf {
    crate::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/retained-exports")
            .join(name),
    )
}

fn dead_report(root_name: &str, file: &str) -> DeadExportsReport {
    compute(&DeadExportsArgs {
        file: PathBuf::from(file),
        names: Vec::new(),
        root: Some(retained_fixture(root_name)),
        tsconfig: None,
        format: None,
        json: false,
    })
    .unwrap()
}

fn find_row<'a>(report: &'a DeadExportsReport, name: &str) -> &'a DeadResult {
    report.results.iter().find(|row| row.name == name).unwrap()
}

#[test]
fn tanstack_start_routes_and_entrypoints_are_retained() {
    let root_route = dead_report("tanstack-start", "src/routes/__root.tsx");
    assert!(!root_route.any_dead);
    assert_eq!(
        find_row(&root_route, "Route").reason,
        Some("tanstack-route")
    );

    let about = dead_report("tanstack-start", "src/routes/about.tsx");
    assert_eq!(find_row(&about, "Route").reason, Some("tanstack-route"));
    assert!(find_row(&about, "unusedHelper").dead());
    assert!(about.any_dead);

    let lazy = dead_report("tanstack-start", "src/routes/items.lazy.tsx");
    assert!(!lazy.any_dead);
    assert_eq!(find_row(&lazy, "Route").reason, Some("tanstack-route"));

    let ns_route = dead_report("tanstack-start", "src/routes/ns.tsx");
    assert!(!ns_route.any_dead);
    assert_eq!(find_row(&ns_route, "Route").reason, Some("tanstack-route"));

    let ctx_route = dead_report("tanstack-start", "src/routes/context.tsx");
    assert!(!ctx_route.any_dead);
    assert_eq!(find_row(&ctx_route, "Route").reason, Some("tanstack-route"));

    let api_route = dead_report("tanstack-start", "src/routes/api.items.ts");
    assert!(!api_route.any_dead);
    assert_eq!(find_row(&api_route, "Route").reason, Some("tanstack-route"));

    let router = dead_report("tanstack-start", "src/router.tsx");
    assert_eq!(
        find_row(&router, "getRouter").reason,
        Some("tanstack-start-entry")
    );
    assert!(find_row(&router, "unusedRouterHelper").dead());
    assert!(router.any_dead);

    let start = dead_report("tanstack-start", "src/start.ts");
    assert_eq!(
        find_row(&start, "startInstance").reason,
        Some("tanstack-start-entry")
    );
    assert!(find_row(&start, "unusedStartHelper").dead());

    let server = dead_report("tanstack-start", "src/server.ts");
    assert_eq!(
        find_row(&server, "handler").reason,
        Some("tanstack-start-entry")
    );
    assert!(find_row(&server, "unusedServerHelper").dead());
}

#[test]
fn tanstack_negative_controls_stay_dead() {
    let ignored = dead_report("tanstack-start", "src/routes/-components/card.tsx");
    assert!(ignored.any_dead);
    assert!(find_row(&ignored, "Route").dead());

    let plain = dead_report("tanstack-start", "src/routes/plain.tsx");
    assert!(plain.any_dead);
    assert!(find_row(&plain, "Route").dead());

    let local = dead_report("tanstack-start", "src/routes/local.tsx");
    assert!(local.any_dead);
    assert!(find_row(&local, "Route").dead());

    let non_tanstack = dead_report("tanstack-non-package", "src/routes/about.tsx");
    assert!(non_tanstack.any_dead);
    assert!(find_row(&non_tanstack, "Route").dead());
}

#[test]
fn tanstack_custom_routes_directory_and_malformed_config() {
    let inside = dead_report("tanstack-router-custom-dir", "app/pages/home.tsx");
    assert!(!inside.any_dead);
    assert_eq!(find_row(&inside, "Route").reason, Some("tanstack-route"));

    let outside = dead_report("tanstack-router-custom-dir", "src/routes/orphan.tsx");
    assert!(outside.any_dead);
    assert!(find_row(&outside, "Route").dead());

    let malformed = dead_report("tanstack-router-malformed-config", "src/routes/home.tsx");
    assert!(!malformed.any_dead);
    assert!(malformed.diagnostics.is_partial());
    let row = find_row(&malformed, "Route");
    assert!(row.uncertain);
    assert!(row.reason.is_none());

    let root_dir = dead_report("tanstack-router-root-dir", "home.tsx");
    assert!(!root_dir.any_dead);
    assert_eq!(find_row(&root_dir, "Route").reason, Some("tanstack-route"));

    let default_cfg = dead_report("tanstack-router-default-config", "src/routes/home.tsx");
    assert!(!default_cfg.any_dead);
    assert_eq!(
        find_row(&default_cfg, "Route").reason,
        Some("tanstack-route")
    );

    let nonstring = dead_report("tanstack-router-nonstring-dir", "src/routes/home.tsx");
    assert!(!nonstring.any_dead);
    assert!(nonstring.diagnostics.is_partial());
    let nonstring_row = find_row(&nonstring, "Route");
    assert!(nonstring_row.uncertain);
    assert!(nonstring_row.reason.is_none());
}

#[test]
fn tanstack_reexport_type_and_non_factory_variants() {
    let variants = dead_report("tanstack-start", "src/routes/variants.tsx");
    assert_eq!(find_row(&variants, "Route").reason, Some("tanstack-route"));
    assert!(find_row(&variants, "helperRoute").dead());
    assert!(find_row(&variants, "ReexportRoute").dead());

    let ns_invalid = dead_report("tanstack-start", "src/routes/ns-invalid.tsx");
    assert!(ns_invalid.any_dead);
    assert!(find_row(&ns_invalid, "Route").dead());
}

#[test]
fn angular_and_tanstack_coexist_in_one_repository() {
    let replaced = dead_report("angular-and-tanstack", "src/config/runtime.prod.ts");
    let runtime = find_row(&replaced, "runtime");
    assert!(runtime.referenced);
    assert_eq!(runtime.importer_count, 1);
    assert_eq!(runtime.reason, Some("angular-file-replacement"));
    assert!(find_row(&replaced, "leftover").dead());

    let entry = dead_report("angular-and-tanstack", "src/entry.server.ts");
    assert_eq!(find_row(&entry, "render").reason, Some("angular-server"));
    assert!(find_row(&entry, "unusedEntry").dead());

    let server = dead_report("angular-and-tanstack", "src/server.ts");
    assert_eq!(
        find_row(&server, "reqHandler").reason,
        Some("angular-server")
    );
    assert_eq!(
        find_row(&server, "handler").reason,
        Some("tanstack-start-entry")
    );
    assert!(find_row(&server, "unusedServer").dead());

    let about = dead_report("angular-and-tanstack", "src/routes/about.tsx");
    assert_eq!(find_row(&about, "Route").reason, Some("tanstack-route"));
    assert!(find_row(&about, "unusedRouteHelper").dead());

    let bad_angular = dead_report(
        "angular-and-tanstack",
        "apps/malformed-angular/src/routes/home.tsx",
    );
    assert!(!bad_angular.any_dead);
    assert!(bad_angular.diagnostics.is_partial());
    let angular_route = find_row(&bad_angular, "Route");
    assert_eq!(angular_route.reason, Some("tanstack-route"));
    assert!(!angular_route.uncertain);
    let angular_unused = find_row(&bad_angular, "unused");
    assert!(angular_unused.uncertain);
    assert!(angular_unused.reason.is_none());

    let bad_tsr = dead_report(
        "angular-and-tanstack",
        "apps/malformed-tsr/src/routes/home.tsx",
    );
    assert!(!bad_tsr.any_dead);
    assert!(bad_tsr.diagnostics.is_partial());
    let tsr_route = find_row(&bad_tsr, "Route");
    assert!(tsr_route.uncertain);
    assert!(tsr_route.reason.is_none());

    let tsr_entry = dead_report(
        "angular-and-tanstack",
        "apps/malformed-tsr/src/entry.server.ts",
    );
    let tsr_render = find_row(&tsr_entry, "render");
    assert_eq!(tsr_render.reason, Some("angular-server"));
    assert!(!tsr_render.uncertain);
}

#[test]
fn tanstack_normalized_routes_directory_and_nonobject_config() {
    let dot = dead_report(
        "tanstack-router-normalized-dir/dot-segment",
        "src/routes/home.tsx",
    );
    assert!(!dot.any_dead);
    assert_eq!(find_row(&dot, "Route").reason, Some("tanstack-route"));

    let dot_ignored = dead_report(
        "tanstack-router-normalized-dir/dot-segment",
        "src/routes/-components/card.tsx",
    );
    assert!(dot_ignored.any_dead);
    assert!(find_row(&dot_ignored, "Route").dead());

    let parent = dead_report(
        "tanstack-router-normalized-dir/parent-segment",
        "src/routes/home.tsx",
    );
    assert!(!parent.any_dead);
    assert_eq!(find_row(&parent, "Route").reason, Some("tanstack-route"));

    let parent_outside = dead_report(
        "tanstack-router-normalized-dir/parent-segment",
        "src/other/orphan.tsx",
    );
    assert!(parent_outside.any_dead);
    assert!(find_row(&parent_outside, "Route").dead());

    let nonobject = dead_report("tanstack-router-nonobject-config", "src/routes/home.tsx");
    assert!(!nonobject.any_dead);
    assert!(nonobject.diagnostics.is_partial());
    let row = find_row(&nonobject, "Route");
    assert!(row.uncertain);
    assert!(row.reason.is_none());
}
