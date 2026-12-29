use crate::common::{run, stdout};
use serde_json::Value;
use std::collections::BTreeSet;
use std::path::Path;

fn fixture_root(name: &str) -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/playwright")
        .join(name)
}

fn run_json(root: &Path, config: Option<&str>, args: &[&str]) -> Value {
    let mut full = args.to_vec();
    full.extend(["--root", root.to_str().unwrap()]);
    if let Some(config) = config {
        full.extend(["--config", config]);
    }
    let output = run(&full);
    serde_json::from_str(&stdout(&output)).unwrap()
}

fn selected_files(plan: &Value) -> BTreeSet<String> {
    plan["selected_tests"]
        .as_array()
        .unwrap()
        .iter()
        .map(|entry| entry["test_file"].as_str().unwrap().to_string())
        .collect()
}

#[test]
fn intercept_depth_selects_layout_spec_without_route_consistency_and_skips_unrelated_go_page() {
    let root = fixture_root("intercept-depth");
    let modal = "app/feed/@modal/(..)photo/[id]/page.tsx";

    let default_plan = run_json(
        &root,
        None,
        &[
            "tests",
            "plan",
            "playwright",
            "--changed-file",
            modal,
            "--format",
            "json",
        ],
    );
    assert_eq!(
        selected_files(&default_plan),
        BTreeSet::from(["specs/navigation.spec.ts".to_string()]),
        "{default_plan}"
    );
    assert_eq!(
        default_plan["unaccounted_changed_files"],
        serde_json::Value::Null
    );

    let routes_plan = run_json(
        &root,
        Some("routes.yml"),
        &[
            "tests",
            "plan",
            "playwright",
            "--changed-file",
            modal,
            "--format",
            "json",
        ],
    );
    assert_eq!(
        selected_files(&routes_plan),
        BTreeSet::from(["specs/navigation.spec.ts".to_string()]),
        "{routes_plan}"
    );
}

#[test]
fn intercepted_routes_fixture_covers_all_markers_and_clean_twins() {
    let root = fixture_root("intercepted-routes");
    let report = run_json(&root, None, &["playwright", "check", "--json"]);
    let routes = report["routes"].as_array().unwrap();
    let intercepted = [
        ("app/feed/@modal/(..)photo/[id]/page.tsx", "/photo/:id"),
        ("app/feed/@modal/(.)item/[id]/page.tsx", "/feed/item/:id"),
        (
            "app/(shop)/gallery/grid/@drawer/(..)(..)photo/[id]/page.tsx",
            "/photo/:id",
        ),
        (
            "app/account/settings/profile/@sheet/(...)photo/[id]/page.tsx",
            "/photo/:id",
        ),
        (
            "app/explore/(..)photo/[photoId]/page.tsx",
            "/photo/:photoId",
        ),
        (
            "app/(marketing)/@promo/(.)campaign/[slug]/page.tsx",
            "/campaign/:slug",
        ),
    ];
    for (file, pattern) in intercepted {
        let entry = routes.iter().find(|r| r["file"] == file).unwrap();
        assert_eq!(entry["route"], pattern, "{entry}");
        assert_eq!(entry["covered"], false, "{entry}");
        let route_str = entry["route"].as_str().unwrap();
        assert!(
            !route_str.contains("(.)") && !route_str.contains("(..)"),
            "{entry}"
        );
        assert!(!route_str.contains("(...)"), "{entry}");
    }
    let warnings = report["warnings"].as_array().unwrap();
    assert_eq!(warnings.len(), intercepted.len(), "{report}");
    for clean in [
        "app/photo/[id]/page.tsx",
        "app/feed/@sidebar/page.tsx",
        "app/(legal)/privacy/page.tsx",
        "app/feed-extra/page.tsx",
    ] {
        let entry = routes.iter().find(|r| r["file"] == clean).unwrap();
        assert_eq!(entry["covered"], true, "{entry}");
        assert!(!warnings
            .iter()
            .any(|w| w.as_str().unwrap().starts_with(clean)));
    }

    let plan_cases: &[(&str, &[&str])] = &[
        (
            "app/feed/@modal/(..)photo/[id]/page.tsx",
            &[
                "specs/feed.spec.ts",
                "specs/feed-archive.spec.ts",
                "specs/item-direct.spec.ts",
            ],
        ),
        (
            "components/FeedModalCard.tsx",
            &[
                "specs/feed.spec.ts",
                "specs/feed-archive.spec.ts",
                "specs/item-direct.spec.ts",
            ],
        ),
        (
            "app/feed/@modal/(.)item/[id]/page.tsx",
            &["specs/feed.spec.ts", "specs/feed-archive.spec.ts"],
        ),
        (
            "app/(shop)/gallery/grid/@drawer/(..)(..)photo/[id]/page.tsx",
            &["specs/gallery-grid.spec.ts"],
        ),
        (
            "app/account/settings/profile/@sheet/(...)photo/[id]/page.tsx",
            &["specs/profile.spec.ts"],
        ),
        (
            "app/explore/(..)photo/[photoId]/page.tsx",
            &["specs/explore.spec.ts"],
        ),
        (
            "app/(marketing)/@promo/(.)campaign/[slug]/page.tsx",
            &["specs/marketing-landing.spec.ts"],
        ),
        ("app/feed-extra/page.tsx", &["specs/feed-extra.spec.ts"]),
        ("app/(legal)/privacy/page.tsx", &["specs/privacy.spec.ts"]),
        ("app/feed/@sidebar/page.tsx", &["specs/feed.spec.ts"]),
    ];
    for config in [None, Some("routes.yml")] {
        for (changed, expected) in plan_cases {
            let plan = run_json(
                &root,
                config,
                &[
                    "tests",
                    "plan",
                    "playwright",
                    "--changed-file",
                    changed,
                    "--format",
                    "json",
                ],
            );
            let want: BTreeSet<String> = expected.iter().map(|s| (*s).to_string()).collect();
            assert_eq!(
                selected_files(&plan),
                want,
                "config={config:?} changed={changed}: {plan}"
            );
        }
    }

    for (config, expected) in [
        (None, &["specs/photo-direct.spec.ts"][..]),
        (
            Some("routes.yml"),
            &[
                "specs/feed.spec.ts",
                "specs/go.spec.ts",
                "specs/photo-direct.spec.ts",
            ][..],
        ),
    ] {
        let plan = run_json(
            &root,
            config,
            &[
                "tests",
                "plan",
                "playwright",
                "--changed-file",
                "app/photo/[id]/page.tsx",
                "--format",
                "json",
            ],
        );
        let want: BTreeSet<String> = expected.iter().map(|s| (*s).to_string()).collect();
        assert_eq!(
            selected_files(&plan),
            want,
            "config={config:?} changed=app/photo/[id]/page.tsx: {plan}"
        );
    }
}

#[test]
fn nested_intercepted_slot_selects_only_its_inner_layout_specs() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/playwright/nested-intercept-slot");
    let plan = run_json(
        &root,
        None,
        &[
            "tests",
            "plan",
            "playwright",
            "--changed-file",
            "app/feed/@modal/inbox/@detail/(.)photo/[id]/page.tsx",
            "--format",
            "json",
        ],
    );
    let want: BTreeSet<String> = ["specs/inbox.spec.ts".to_string()].into_iter().collect();
    assert_eq!(selected_files(&plan), want, "{plan}");
}

#[test]
fn partial_and_exact_visits_share_the_feed_slot_without_linking_the_canonical_photo() {
    let root = fixture_root("intercept-shared");
    let plan = run_json(
        &root,
        None,
        &[
            "tests",
            "plan",
            "playwright",
            "--changed-file",
            "app/feed/@modal/(..)photo/[id]/page.tsx",
            "--format",
            "json",
        ],
    );
    assert_eq!(
        selected_files(&plan),
        BTreeSet::from(["specs/feed.spec.ts".to_string()])
    );
    let warnings = plan["warnings"].as_array().unwrap();
    assert_eq!(warnings.len(), 1);
    assert_eq!(warnings[0]["type"], "playwright-navigation-unresolved");
    assert_eq!(warnings[0]["file"], "specs/partial.spec.ts");
}
