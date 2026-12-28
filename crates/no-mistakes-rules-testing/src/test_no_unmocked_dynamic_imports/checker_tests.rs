use super::*;

fn fixture() -> PathBuf {
    no_mistakes_rule_kernel::paths::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/codebase-analysis/test-no-unmocked-dynamic-imports/fixture"),
    )
}

fn import(specifier: &str) -> ast::DynamicImport {
    ast::DynamicImport {
        offset: 0,
        deferred: false,
        specifier: Some(specifier.to_owned()),
        line: 1,
    }
}

#[test]
fn unresolved_import_branches_are_reported() {
    let root = fixture();
    let evaluation = Evaluation {
        root: &root,
        file: &root.join("tests/next-line-disabled.test.mts"),
        mocks: &HashSet::from([PathBuf::from("external-lib")]),
        dependency_cache: &DashMap::new(),
    };
    let evaluate =
        |import| evaluation.evaluate(import, |_| None, |_| unreachable!(), |_| unreachable!());
    let missing = evaluate(import("./missing.mts"));
    assert_eq!(missing.findings[0].import.as_deref(), Some("./missing.mts"));
    let external = evaluate(import("external-lib"));
    assert!(external.covered && external.findings.is_empty());
}

#[test]
fn mocked_dynamic_import_target_skips_transitive_dependency_checks() {
    let root = fixture();
    let target = root.join("src/lazy.mts");
    let evaluation = Evaluation {
        root: &root,
        file: &root.join("tests/good.test.mts"),
        mocks: &HashSet::from([target.clone()]),
        dependency_cache: &DashMap::new(),
    };
    let outcome = evaluation.evaluate(
        import("../src/lazy.mts"),
        |_| Some(target),
        |_| unreachable!(),
        |_| unreachable!(),
    );
    assert!(outcome.covered && outcome.findings.is_empty());
}

#[test]
fn repeated_dynamic_import_target_uses_dependency_cache() {
    let root = fixture();
    let target = root.join("src/lazy.mts");
    let dependency_cache = DashMap::new();
    let evaluation = Evaluation {
        root: &root,
        file: &root.join("tests/bad.test.mts"),
        mocks: &HashSet::new(),
        dependency_cache: &dependency_cache,
    };
    let resolve = |_: &str| Some(target.clone());
    let first = evaluation.evaluate(
        import("../src/lazy.mts"),
        resolve,
        |_| vec![root.join("src/child.mts")],
        |_| unreachable!(),
    );
    assert_eq!(
        dependency_cache.get(&target).unwrap().as_slice(),
        &[root.join("src/child.mts")]
    );
    let second = evaluation.evaluate(
        import("../src/lazy.mts"),
        resolve,
        |_| unreachable!(),
        |_| unreachable!(),
    );
    assert_eq!(dependency_cache.len(), 1);
    assert_eq!(first.findings, second.findings);
    assert_eq!(second.findings.len(), 2);
}
