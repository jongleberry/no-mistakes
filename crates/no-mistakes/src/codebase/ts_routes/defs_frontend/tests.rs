use super::*;
use std::path::{Path, PathBuf};

#[test]
fn root_page_maps_to_slash() {
    let p = Path::new("page.tsx");
    assert_eq!(path_to_route_pattern(p), "/");
}

#[test]
fn route_group_is_skipped() {
    let p = Path::new("(user)/user/[idOrUsername]/page.tsx");
    assert_eq!(path_to_route_pattern(p), "/user/:idOrUsername");
}

#[test]
fn slug_dynamic_segment() {
    let p = Path::new("communities/[slug]/settings/page.tsx");
    assert_eq!(path_to_route_pattern(p), "/communities/:slug/settings");
}

#[test]
fn catch_all_maps_to_wildcard() {
    let p = Path::new("[...rest]/page.tsx");
    assert_eq!(path_to_route_pattern(p), "/*");
}

#[test]
fn optional_catch_all_maps_to_optional_wildcard() {
    let p = Path::new("docs/[[...rest]]/page.tsx");
    assert_eq!(path_to_route_pattern(p), "/docs/**");
}

#[test]
fn parallel_and_private_segments_are_skipped() {
    let p = Path::new("@modal/_drafts/[id]/page.tsx");
    assert_eq!(path_to_route_pattern(p), "/:id");
}

#[test]
fn interception_counts_only_visible_route_segments() {
    let app = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/playwright/intercept-depth/app");
    let routes = collect_frontend_routes(&app);
    assert_eq!(routes, ["/feed", "/go", "/photo/:id", "/photo/:id"]);
    for path in [
        "feed/list/(..)(..)photo/page.tsx",
        "feed/list/(...)photo/page.tsx",
    ] {
        assert_eq!(path_to_route_pattern(Path::new(path)), "/photo");
    }
}

#[test]
fn intercepting_prefix_is_stripped() {
    let p = Path::new("(.)photo/[id]/page.tsx");
    assert_eq!(path_to_route_pattern(p), "/photo/:id");
}

#[test]
fn intercepting_prefix_then_private_or_parallel_segment_is_skipped() {
    let p = Path::new("(.)_drafts/(..)@modal/[id]/page.tsx");
    assert_eq!(path_to_route_pattern(p), "/:id");
}

#[test]
fn two_level_intercepting_prefix_is_stripped() {
    let p = Path::new("(..)(..)photos/[id]/page.tsx");
    assert_eq!(path_to_route_pattern(p), "/photos/:id");
}

#[test]
fn intercepting_helpers_classify_markers_owners_and_shapes() {
    assert!(has_intercepting_prefix("(.)photo"));
    assert!(has_intercepting_prefix("(..)photo"));
    assert!(has_intercepting_prefix("(..)(..)photo"));
    assert!(has_intercepting_prefix("(...)photo"));
    assert!(has_intercepting_prefix("(..)[id]"));
    assert!(!has_intercepting_prefix("(.)"));
    assert!(!has_intercepting_prefix("(..)"));
    assert!(!has_intercepting_prefix("(..)(..)"));
    assert!(!has_intercepting_prefix("(...)"));
    assert!(!has_intercepting_prefix("(marketing)"));
    assert!(!has_intercepting_prefix("@modal"));

    assert_eq!(
        path_to_route_pattern(Path::new("feed/(..)/page.tsx")),
        "/feed"
    );
    assert_eq!(
        path_to_route_pattern(Path::new("feed/(..)(..)/page.tsx")),
        "/feed"
    );
    assert_eq!(
        path_to_route_pattern(Path::new("feed/(..)(group)/photo/page.tsx")),
        "/photo"
    );
    assert_eq!(
        path_to_route_pattern(Path::new("feed/@modal/(..)[id]/page.tsx")),
        "/:id"
    );

    assert_eq!(
        intercepting_owner_dir(Path::new("feed/@modal/(..)photo/[id]/page.tsx")),
        Some(PathBuf::from("feed"))
    );
    assert_eq!(
        intercepting_owner_dir(Path::new("feed/@modal/(group)/(..)photo/[id]/page.tsx")),
        Some(PathBuf::from("feed"))
    );
    assert_eq!(
        intercepting_owner_dir(Path::new(
            "feed/@modal/inbox/@detail/(.)photo/[id]/page.tsx"
        )),
        Some(PathBuf::from("feed/@modal/inbox"))
    );
    assert_eq!(
        intercepting_owner_dir(Path::new(
            "feed/@modal/inbox/@detail/(sub)/(.)photo/[id]/page.tsx"
        )),
        Some(PathBuf::from("feed/@modal/inbox"))
    );
    assert_eq!(
        intercepting_owner_dir(Path::new("(marketing)/@promo/(.)campaign/[slug]/page.tsx")),
        Some(PathBuf::from("(marketing)"))
    );
    assert_eq!(
        intercepting_owner_dir(Path::new(
            "(shop)/gallery/grid/@drawer/(..)(..)photo/[id]/page.tsx"
        )),
        Some(PathBuf::from("(shop)/gallery/grid"))
    );
    assert_eq!(
        intercepting_owner_dir(Path::new(
            "account/settings/profile/@sheet/(...)photo/[id]/page.tsx"
        )),
        Some(PathBuf::from("account/settings/profile"))
    );
    assert_eq!(
        intercepting_owner_dir(Path::new("explore/(..)photo/[photoId]/page.tsx")),
        Some(PathBuf::from("explore"))
    );
    assert_eq!(
        intercepting_owner_dir(Path::new("@modal/(.)photo/[id]/page.tsx")),
        Some(PathBuf::new())
    );
    assert_eq!(
        intercepting_owner_dir(Path::new("@modal/photos/(.)[id]/page.tsx")),
        Some(PathBuf::new())
    );
    assert_eq!(
        intercepting_owner_dir(Path::new("feed/@modal/photos/(.)[id]/page.tsx")),
        Some(PathBuf::from("feed"))
    );
    assert_eq!(
        intercepting_owner_dir(Path::new("feed/@sidebar/page.tsx")),
        None
    );
    assert_eq!(
        intercepting_owner_dir(Path::new("(legal)/privacy/page.tsx")),
        None
    );

    assert!(same_route_shape("/photo/:id", "/photo/:photoId"));
    assert!(same_route_shape("/feed/item/:id", "/feed/item/:itemId"));
    assert!(!same_route_shape("/photo/:id", "/feed"));
    assert!(!same_route_shape("/photo/:id", "/photo/:id/comments"));
}

#[test]
fn static_nested_path() {
    let p = Path::new("communities/page.tsx");
    assert_eq!(path_to_route_pattern(p), "/communities");
}

#[test]
fn absolute_path_components_skip_root_prefix() {
    let p = Path::new("/repo/web/app/page.tsx");
    assert_eq!(path_to_route_pattern(p), "/repo/web/app");
}

#[test]
fn collect_frontend_routes_finds_pages() {
    let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/codebase-analysis")
        .join("routes")
        .join("good")
        .join("fixture")
        .join("web")
        .join("app");
    let routes = collect_frontend_routes(&root);
    assert!(routes.contains(&"/communities".to_string()));
    assert!(routes.contains(&"/communities/:slug".to_string()));
    assert!(routes.contains(&"/user/:id".to_string()));
}

#[test]
fn public_frontend_route_collector_applies_gitignore_outside_git() {
    let dir = crate::test_support::materialize_gitignore_fixture("non-git-discovery");

    let routes = collect_frontend_routes(dir.path());

    assert!(routes.contains(&"/app".to_string()));
    assert!(!routes.contains(&"/ignored".to_string()));
}

#[test]
fn collect_frontend_routes_from_files_filters_and_sorts_pages() {
    let root = Path::new("/repo/web/app");
    let files = vec![
        PathBuf::from("/repo/web/app/users/[id]/page.tsx"),
        PathBuf::from("/repo/web/app/page.js"),
        PathBuf::from("/repo/web/app/users/layout.tsx"),
        PathBuf::from("/repo/web/app/users/[id]/route.ts"),
        PathBuf::from("/repo/other/page.tsx"),
    ];

    let routes = collect_frontend_routes_from_files(root, &files);

    assert_eq!(
        routes,
        vec![
            (PathBuf::from("/repo/web/app/page.js"), "/".to_string()),
            (
                PathBuf::from("/repo/web/app/users/[id]/page.tsx"),
                "/users/:id".to_string()
            )
        ]
    );
}
