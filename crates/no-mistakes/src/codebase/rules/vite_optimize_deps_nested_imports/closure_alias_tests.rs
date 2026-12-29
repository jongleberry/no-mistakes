use super::closure::runtime_imports;
use super::entry_imports::RuntimeImport;
use crate::codebase::rules::source_store_for_files;
use crate::codebase::ts_resolver;
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::collections::BTreeSet;
use std::path::PathBuf;

fn closure_result(scenario: &str) -> Result<Vec<RuntimeImport>, Box<RuleFinding>> {
    let root = ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/rules/vite-optimize-deps-nested-imports/fixture")
            .join(scenario),
    );
    let dir = root.join("packages/widgets");
    let manifest: serde_json::Value = serde_json::from_str(
        &std::fs::read_to_string(dir.join("package.json")).expect("package.json"),
    )
    .expect("package.json");
    let sources = source_store_for_files(&[]);
    runtime_imports(
        &root,
        &dir,
        &manifest,
        "widgets",
        &sources,
        &[],
        &BTreeSet::new(),
        &super::imports_map::parse(&manifest),
    )
}

#[test]
fn closure_follows_a_local_imports_alias_target() {
    let imports = closure_result("import-alias-local-gap").expect("fixture entry parses");
    assert!(imports.iter().any(|import| {
        import.package == "items" && import.file == "packages/widgets/src/util.js"
    }));
    assert!(imports.iter().any(|import| {
        import.specifier == "#internal/util" && import.file == "packages/widgets/index.js"
    }));
}

#[test]
fn closure_applies_a_package_imports_alias_target() {
    let imports = closure_result("import-alias-package-uncovered").expect("fixture entry parses");
    assert_eq!(imports.len(), 1);
    assert_eq!(imports[0].package, "items");
    assert_eq!(imports[0].specifier, "items");
    assert_eq!(imports[0].text, "#dep");
}

#[test]
fn closure_reports_an_unresolvable_imports_alias_target() {
    let Err(finding) = closure_result("import-alias-unresolvable") else {
        panic!("an unresolvable alias target is unanalyzable");
    };
    assert_eq!(finding.target.as_deref(), Some("unanalyzable"));
    assert!(finding.message.contains("#broken"));
    assert!(finding.message.contains("cannot be resolved"));
}
