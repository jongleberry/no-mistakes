use super::tests::{args, compute, named_fixture};
use super::{run_json, DeadExportsReport};

mod vite_and_flat;

pub(super) fn report(file: &str) -> DeadExportsReport {
    let mut options = args(file, &[]);
    options.root = Some(named_fixture("queries-react-router"));
    compute(&options).unwrap()
}

#[test]
fn registered_router_files() {
    for file in [
        "web/views/layout.tsx",
        "web/views/home.tsx",
        "web/routes/login.tsx",
        "web/routes/account/route.tsx",
        "web/routes/blog/index.tsx",
        "web/posts/article.ts",
        "configured/site/routes/visible.ts",
        "dynamic/app/known.ts",
        "remix-vite-options/web/routes/login.tsx",
        "remix-vite-routes/web/root.tsx",
        "spread-dir/web/root.tsx",
        "spread-dir/web/routes/login.tsx",
        "pushed-routes/app/views/layout.tsx",
        "remix-helper-routes/app/routes/login.tsx",
        "remix-route-config/app/views/login.tsx",
    ] {
        let result = report(file);
        assert!(!result.any_dead, "{file}");
        assert!(!result.results.is_empty());
        for row in result.results {
            let expected = if file.ends_with("root.tsx") {
                "react-router-root"
            } else {
                "react-router-route"
            };
            assert_eq!(row.reason, Some(expected), "{file}");
            assert_eq!(row.importer_count, 0);
            assert!(!row.referenced && !row.uncertain);
        }
    }
}

#[test]
fn router_excludes_unregistered_modules() {
    for file in [
        "web/views/unused.ts",
        "configured/site/routes/ignored.ts",
        "plain/app/routes/unused.ts",
        "web/routes/account/helper.ts",
        "web/routes/account/index.tsx",
        "web/routes/folder/nested/route.ts",
        "web/routes/login.test.ts",
        "web/routes/helper.mts",
        "web/routes/.hidden.ts",
        "web/entry.client.tsx",
        "remix-vite-options/web/routes/login.test.ts",
        "remix-route-config/app/routes/unregistered.tsx",
    ] {
        assert!(report(file).any_dead, "{file}");
    }
}

#[test]
fn router_distinguishes_contracts() {
    for (file, reason, dead) in [
        (
            "web/views/profile.ts",
            "react-router-route",
            &["Layout", "action"][..],
        ),
        ("web/root.tsx", "react-router-root", &["unused"]),
        (
            "web/entry.server.tsx",
            "react-router-server-entry",
            &["loader"],
        ),
        (
            "remix/app/routes/login.ts",
            "react-router-route",
            &["middleware"],
        ),
        (
            "dynamic/app/routes/login.ts",
            "react-router-unknown",
            &["helper"],
        ),
        (
            "remix-vite-routes/web/custom/page.tsx",
            "react-router-unknown",
            &["helper"],
        ),
        (
            "remix-vite-presets/web/routes/page.tsx",
            "react-router-unknown",
            &["helper"],
        ),
        (
            "unknown-dir/web/routes/login.tsx",
            "react-router-unknown",
            &["helper"],
        ),
        (
            "unknown-dir/web/root.tsx",
            "react-router-unknown",
            &["unused"],
        ),
        (
            "unknown-dir/web/entry.server.tsx",
            "react-router-unknown",
            &["loader"],
        ),
    ] {
        let result = report(file);
        assert!(result.any_dead, "{file}");
        for row in result.results {
            if dead.contains(&row.name.as_str()) {
                assert!(row.dead(), "{file} {}", row.name);
            } else {
                assert_eq!(row.reason, Some(reason), "{file} {}", row.name);
                assert_eq!(row.uncertain, reason == "react-router-unknown");
                assert!(!row.dead());
            }
        }
    }
}

#[test]
fn router_unknown_is_neither_dead_nor_confirmed() {
    let mut options = args("dynamic/app/routes/login.ts", &["loader"]);
    options.root = Some(named_fixture("queries-react-router"));
    let result: serde_json::Value = serde_json::from_str(&run_json(options).unwrap()).unwrap();
    assert_eq!(result["anyDead"], false);
    assert_eq!(
        result["results"][0],
        serde_json::json!({
            "name": "loader", "reason": "react-router-unknown",
            "importerCount": 0, "referenced": false, "uncertain": true
        })
    );
    for file in [
        "pushed-routes/app/routes/login.tsx",
        "pushed-routes/app/routes/nested.tsx",
    ] {
        let pushed = report(file);
        assert!(!pushed.any_dead, "{file}");
        assert_eq!(pushed.results.len(), 1, "{file}");
        assert_eq!(
            pushed.results[0].reason,
            Some("react-router-unknown"),
            "{file}"
        );
        assert!(pushed.results[0].uncertain, "{file}");
    }
}

#[test]
fn framework_evidence_uses_the_owning_app() {
    let root = named_fixture("queries-router-mode");
    for (file, expected) in [
        ("spa/app/root.tsx", None),
        ("spa/app/routes/page.ts", None),
        ("remix-spa/app/routes/page.ts", None),
        ("hoisted/site/app/root.tsx", Some("react-router-root")),
        ("config/app/root.tsx", Some("react-router-root")),
        ("imported/app/routes/page.ts", Some("react-router-route")),
        (
            "remix-config/app/routes/page.ts",
            Some("react-router-route"),
        ),
        ("remix-vite/app/routes/page.ts", Some("react-router-route")),
    ] {
        let target =
            super::resolve_target_with_config(std::path::Path::new(file), Some(&root), None, None)
                .unwrap();
        let analysis = super::super::reverse::build_reverse_analysis(&target).unwrap();
        let consumer = super::router::select(&target, &analysis);
        let symbols = analysis.symbols(&target).unwrap();
        assert_eq!(consumer.is_some(), expected.is_some(), "{file}");
        for export in symbols.listed_exports() {
            assert_eq!(
                consumer.as_ref().and_then(|c| c.reason(export)),
                expected,
                "{file}"
            );
        }
        let mut options = args(file, &[]);
        options.root = Some(root.clone());
        let result = compute(&options).unwrap();
        assert_eq!(result.any_dead, expected.is_none(), "{file}");
        assert!(result
            .results
            .iter()
            .all(|row| row.dead() == expected.is_none()));
    }
}
