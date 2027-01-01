use super::*;

// Output cases moved to cli_rra_snapshot_unconstructed_error_class.

#[test]
fn tsconfig_visible_virtual_modules_prove_declared_bases_only() {
    crate::tests::ensure_installed();
    let source = fixture()
        .parent()
        .unwrap()
        .join("virtual-module-types/fixture");
    // A private copy keeps parser counts from colliding with the parity test.
    let saved = no_mistakes_core::test_support::materialize_saved_fixture(&source);
    // Canonical, because the macOS temporary directory is a symlink.
    let root = no_mistakes_core::codebase::ts_resolver::normalize_path(
        &saved.path().canonicalize().unwrap(),
    );
    // An `extends` path without a json suffix must load inherited `types`. The included
    // declaration is also a `types` entry and must not be parsed again.
    let observer = no_mistakes_core::diagnostics::InvocationObserver::new(true);
    no_mistakes_core::ast::begin_parse_count(&root);
    let _report = {
        let _guard = no_mistakes_core::diagnostics::InvocationGuard::install(observer.clone());
        diagnostic_report(&root)
    };
    let parses = no_mistakes_core::ast::finish_parse_count(&root);
    let local = root.join("types/local-export.d.ts");
    assert_eq!(parses.get(&local), Some(&1), "{parses:#?}");
    assert!(parses.values().all(|count| *count == 1), "{parses:#?}");
    let work = observer.snapshot().work;
    // Supplemental collection is only the two `types` entries outside the
    // analyzed set. The included declaration stays on the project fact pass.
    assert_eq!(work["ts_facts.collections"], 2, "{work:#?}");
    assert_eq!(work["ts_facts.files"], 2, "{work:#?}");
    assert_eq!(work["check.fact_collections"], 1, "{work:#?}");
}
