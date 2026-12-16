use super::*;
use std::path::PathBuf;
fn fixture() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/codebase-analysis/no-nextjs-api-routes/fixture")
}

#[test]
fn route_matching_rejects_paths_outside_target_roots() {
    let root = fixture();
    let target_roots = vec![root.join("web")];
    let outside = root.join("other/app/api/users/route.ts");

    assert!(finding_for_file(&root, &target_roots, &outside, "", false).is_none());
    assert!(!is_nextjs_api_route(&outside, &target_roots));
}

#[test]
fn route_matching_rejects_non_route_paths_inside_target_roots() {
    let root = fixture();
    let target_roots = vec![root.join("web")];
    let inside = root.join("web/app/page.tsx");

    assert!(finding_for_file(&root, &target_roots, &inside, "", false).is_none());
    assert!(!is_nextjs_api_route(&inside, &target_roots));
}

use super::prepared::{collect_routes, RouteFacts};

#[test]
fn fact_runner_ignores_missing_source_outside_target_roots_and_for_non_routes() {
    let root = fixture();
    let inside = root.join("web/app/api/users/route.ts");
    let files = [
        root.join("other/app/api/users/route.ts"),
        root.join("web/app/page.tsx"),
        inside.clone(),
    ];
    let routes = collect_routes(&files, &[root.join("web")], |path| {
        assert_eq!(path, inside);
        Some(RouteFacts {
            source: Some("export function GET() {}"),
            parse_error: false,
        })
    })
    .unwrap();
    assert_eq!(routes.len(), 1);
    assert_eq!(routes[0].path, inside);
}

#[test]
fn fact_runner_skips_missing_facts_inside_target_roots() {
    let root = fixture();
    let files = [root.join("web/app/api/users/route.ts")];
    assert!(collect_routes(&files, &[root.join("web")], |_| None)
        .unwrap()
        .is_empty());
}

#[test]
fn fact_runner_requires_source_for_target_files() {
    let root = fixture();
    let files = [root.join("web/app/api/users/route.ts")];
    let err = collect_routes(&files, &[root.join("web")], |_| {
        Some(RouteFacts {
            source: None,
            parse_error: false,
        })
    })
    .unwrap_err();
    assert!(err.to_string().contains("requires source facts"), "{err:?}");
}

#[test]
fn fact_runner_skips_parse_errors_for_route_files() {
    let root = fixture();
    let files = [root.join("web/app/api/users/route.ts")];
    assert!(
        collect_routes(&files, &[root.join("web")], |_| Some(RouteFacts {
            source: None,
            parse_error: true
        }))
        .unwrap()
        .is_empty()
    );
}
