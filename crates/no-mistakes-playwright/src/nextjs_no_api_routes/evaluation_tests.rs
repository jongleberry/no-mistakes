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
