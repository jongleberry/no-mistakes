use super::super::module_urls::unresolved_glob_alias_rows;
use super::super::{compute, ResolveCheckArgs, ResolveCheckReport};
use std::path::PathBuf;

fn report(file: &str) -> ResolveCheckReport {
    let fixture = crate::test_support::materialize_saved_fixture(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/import-meta-glob-alias-workspace"),
    );
    compute(&ResolveCheckArgs {
        files: vec![PathBuf::from(format!("packages/app/src/{file}.ts"))],
        root: Some(crate::codebase::ts_resolver::normalize_path(fixture.path())),
        tsconfig: None,
        format: None,
        json: false,
    })
    .unwrap()
}

#[test]
fn a_glob_alias_a_tsconfig_path_names_is_an_ordinary_import() {
    for file in [
        "clean",
        "resolvable",
        "resolvable-exclusion",
        "resolvable-base",
    ] {
        let report = report(file);
        assert!(report.all_resolve, "{file}");
        assert!(report.imports.iter().all(|row| !row.computed), "{file}");
    }
}

#[test]
fn a_glob_alias_no_tsconfig_path_names_is_an_unknown_import() {
    for (file, specifier) in [
        ("unresolvable", "~missing/*.ts"),
        ("unresolvable-exclusion", "!~missing/private.ts"),
        ("unresolvable-base", "~missing/routes"),
    ] {
        let report = report(file);
        assert!(!report.all_resolve, "{file}");
        assert_eq!(report.unresolved, [specifier], "{file}");
        assert!(report.imports.iter().all(|row| row.computed), "{file}");
    }
}

#[test]
fn a_glob_call_with_two_unresolved_aliases_lists_each_once() {
    let report = report("unresolvable-pair");
    assert!(!report.all_resolve);
    assert_eq!(report.unresolved, ["~missing-a/*.ts", "~missing-b/*.ts"]);
    assert_eq!(report.imports.len(), 2);
    assert!(report.imports.iter().all(|row| row.computed));
}

#[test]
fn only_globs_with_alias_inputs_are_checked() {
    let tsconfig = crate::codebase::ts_resolver::TsConfig::default();
    let resolver = crate::codebase::ts_resolver::ImportResolver::new(&tsconfig);
    assert!(unresolved_glob_alias_rows(&[], &resolver).is_empty());
}
