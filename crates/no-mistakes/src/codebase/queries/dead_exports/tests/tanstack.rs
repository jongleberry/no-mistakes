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
