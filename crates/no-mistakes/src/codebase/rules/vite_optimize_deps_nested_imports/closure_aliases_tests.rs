use super::closure_aliases;
use super::entry_imports::RuntimeImport;
use super::imports_map::{self, ImportAliases};
use crate::codebase::ts_resolver::{self, ImportResolver, TsConfig};
use std::collections::{BTreeSet, VecDeque};
use std::path::{Path, PathBuf};

fn fixture_root(scenario: &str) -> PathBuf {
    ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/rules/vite-optimize-deps-nested-imports/fixture")
            .join(scenario),
    )
}

fn manifest(root: &Path) -> serde_json::Value {
    serde_json::from_str(
        &std::fs::read_to_string(root.join("packages/widgets/package.json"))
            .expect("package.json"),
    )
    .expect("package.json")
}

fn import(specifier: &str) -> RuntimeImport {
    RuntimeImport {
        package: specifier.to_string(),
        specifier: specifier.to_string(),
        text: specifier.to_string(),
        line: 1,
        file: "packages/widgets/index.js".to_string(),
    }
}

fn apply(
    root: &Path,
    aliases: &ImportAliases,
    declared: &BTreeSet<String>,
    import: &mut RuntimeImport,
    pending: &mut VecDeque<PathBuf>,
) -> Result<bool, Box<no_mistakes_rule_kernel::finding::RuleFinding>> {
    let tsconfig = TsConfig::default();
    let resolver = ImportResolver::new(&tsconfig);
    let dir = root.join("packages/widgets");
    closure_aliases::apply(
        root,
        &dir,
        &resolver,
        pending,
        import,
        aliases,
        declared,
        "widgets",
    )
}

#[test]
fn apply_pushes_a_local_imports_alias_target() {
    let root = fixture_root("import-alias-local-gap");
    let aliases = imports_map::parse(&manifest(&root));
    let mut pending = VecDeque::new();
    let mut alias = import("#internal/util");
    let keep = apply(&root, &aliases, &BTreeSet::new(), &mut alias, &mut pending)
        .expect("local target resolves");
    assert!(keep);
    assert_eq!(
        pending.pop_front(),
        Some(root.join("packages/widgets/src/util.js"))
    );
    assert_eq!(alias.specifier, "#internal/util");
}

#[test]
fn apply_rewrites_a_package_imports_alias_target() {
    let root = fixture_root("import-alias-package-uncovered");
    let aliases = imports_map::parse(&manifest(&root));
    let mut pending = VecDeque::new();
    let mut alias = import("#dep");
    let keep = apply(&root, &aliases, &BTreeSet::new(), &mut alias, &mut pending)
        .expect("package target resolves");
    assert!(keep);
    assert!(pending.is_empty());
    assert_eq!(alias.package, "items");
    assert_eq!(alias.specifier, "items");
    assert_eq!(alias.text, "#dep");
}

#[test]
fn apply_treats_non_script_node_and_self_alias_targets_as_resolved() {
    let root = fixture_root("import-alias-non-script");
    let aliases = imports_map::parse(&manifest(&root));
    let declared = BTreeSet::new();
    for name in ["#data", "#styles", "#node-fs", "#files", "#self"] {
        let mut pending = VecDeque::new();
        let mut alias = import(name);
        let keep = apply(&root, &aliases, &declared, &mut alias, &mut pending)
            .unwrap_or_else(|_| panic!("{name} should resolve with nothing to follow"));
        assert!(!keep, "{name} should not remain as an uncovered runtime import");
        assert!(pending.is_empty(), "{name} should not enqueue a script");
    }
}

#[test]
fn apply_keeps_a_declared_builtin_alias_target() {
    let root = fixture_root("import-alias-non-script");
    let mut value = manifest(&root);
    value["imports"]["#events"] = serde_json::json!("events");
    let aliases = imports_map::parse(&value);
    let declared = BTreeSet::from(["events".to_string()]);
    let mut pending = VecDeque::new();
    let mut alias = import("#events");
    let keep = apply(&root, &aliases, &declared, &mut alias, &mut pending)
        .expect("declared builtin resolves");
    assert!(keep);
    assert_eq!(alias.package, "events");
    assert_eq!(alias.specifier, "events");
    assert_eq!(alias.text, "#events");
}

#[test]
fn apply_reports_a_missing_non_script_alias_target() {
    let root = fixture_root("import-alias-non-script-missing");
    let aliases = imports_map::parse(&manifest(&root));
    let mut pending = VecDeque::new();
    let mut alias = import("#missing-data");
    let Err(finding) = apply(&root, &aliases, &BTreeSet::new(), &mut alias, &mut pending) else {
        panic!("a missing non-script alias target is unanalyzable");
    };
    assert_eq!(finding.target.as_deref(), Some("unanalyzable"));
    assert!(finding.message.contains("#missing-data"));
    assert!(finding.message.contains("cannot be resolved"));
}

#[test]
fn apply_reports_an_unresolvable_imports_alias_target() {
    let root = fixture_root("import-alias-unresolvable");
    let aliases = imports_map::parse(&manifest(&root));
    let mut pending = VecDeque::new();
    let mut alias = import("#broken");
    let Err(finding) = apply(&root, &aliases, &BTreeSet::new(), &mut alias, &mut pending) else {
        panic!("an unresolvable alias target is unanalyzable");
    };
    assert_eq!(finding.target.as_deref(), Some("unanalyzable"));
    assert!(finding.message.contains("#broken"));
    assert!(finding.message.contains("cannot be resolved"));
}
