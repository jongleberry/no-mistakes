use super::report;
use crate::codebase::queries::dead_exports::router;
use crate::codebase::queries::dead_exports::tests::{args, compute, named_fixture};
use crate::codebase::queries::reverse::build_reverse_analysis;
use crate::codebase::queries::shared::resolve_target_with_config;

#[test]
fn unreadable_remix_vite_and_flat_options_stay_uncertain() {
    for file in [
        "remix-vite-namespace/web/routes/login.tsx",
        "remix-vite-cjs-require/web/routes/login.tsx",
    ] {
        let res = report(file);
        assert!(!res.any_dead && res.results.len() == 1, "{file}");
        assert_eq!(res.results[0].reason, Some("react-router-route"), "{file}");
        assert!(!res.results[0].uncertain, "{file}");
    }

    for file in [
        "flat-ignored-dynamic/app/helpers/unused.ts",
        "flat-ignored-dynamic/app/routes/.hidden.ts",
        "flat-root-dynamic/outside/other.tsx",
        "flat-missing-root/app/routes/login.tsx",
    ] {
        assert!(report(file).any_dead, "{file}");
    }

    for file in [
        "flat-ignored-dynamic/app/routes/login.test.ts",
        "flat-root-dynamic/app/pages/about.tsx",
        "flat-spread-override/app/routes/login.tsx",
    ] {
        let res = report(file);
        assert!(!res.any_dead && res.results.len() == 1, "{file}");
        assert_eq!(
            res.results[0].reason,
            Some("react-router-unknown"),
            "{file}"
        );
        assert!(res.results[0].uncertain, "{file}");
    }

    for (file, dead) in [
        ("remix-vite-callback/web/routes/login.tsx", &["helper"][..]),
        ("remix-vite-callback/web/root.tsx", &["unused"]),
        ("remix-vite-ident/web/routes/login.tsx", &["helper"]),
        ("remix-vite-conditional/web/routes/login.tsx", &["helper"]),
        ("remix-vite-wrapped/web/routes/login.tsx", &["helper"]),
        ("remix-vite-reassigned/web/routes/login.tsx", &["helper"]),
        ("remix-vite-function-decl/web/routes/login.tsx", &["helper"]),
        (
            "remix-vite-helper-mutation/web/routes/login.tsx",
            &["helper"],
        ),
        ("remix-vite-init-mutation/web/routes/login.tsx", &["helper"]),
        (
            "remix-vite-block-mutation/web/routes/login.tsx",
            &["helper"],
        ),
        (
            "remix-vite-export-default-specifier/web/routes/login.tsx",
            &["helper"],
        ),
        (
            "remix-vite-ignored-dynamic/web/routes/login.tsx",
            &["helper"],
        ),
        ("flat-ignored-dynamic/app/routes/login.tsx", &["helper"]),
        ("flat-root-dynamic/app/routes/login.tsx", &["helper"]),
    ] {
        let result = report(file);
        assert!(result.any_dead && !result.results.is_empty(), "{file}");
        for row in result.results {
            if dead.contains(&row.name.as_str()) {
                assert!(row.dead(), "{file} {}", row.name);
            } else {
                assert_eq!(row.reason, Some("react-router-unknown"), "{file}");
                assert!(row.uncertain, "{file}");
                assert!(!row.dead(), "{file}");
            }
        }
    }
}

#[test]
fn remix_vite_near_misses_and_react_mode_callbacks() {
    let root = named_fixture("queries-router-mode");
    for (file, expected) in [
        ("remix-vite-shadowed/app/routes/page.ts", None),
        ("remix-vite-unused-plugin/app/routes/page.ts", None),
        ("remix-vite-other-export/app/routes/page.ts", None),
        ("remix-vite-type-only/app/routes/page.ts", None),
        (
            "remix-vite-react-callback/web/routes/page.ts",
            Some("react-router-unknown"),
        ),
        (
            "remix-vite-shadowed-define/web/routes/page.ts",
            Some("react-router-unknown"),
        ),
    ] {
        let target =
            resolve_target_with_config(std::path::Path::new(file), Some(&root), None, None)
                .unwrap();
        let analysis = build_reverse_analysis(&target).unwrap();
        let consumer = router::select(&target, &analysis);
        let symbols = analysis.symbols(&target).unwrap();
        assert_eq!(consumer.is_some(), expected.is_some(), "{file}");
        let listed: Vec<_> = symbols.listed_exports().collect();
        assert!(!listed.is_empty(), "{file}");
        for export in listed {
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
        assert!(!result.results.is_empty(), "{file}");
        assert!(result
            .results
            .iter()
            .all(|row| row.dead() == expected.is_none()));
    }
}
