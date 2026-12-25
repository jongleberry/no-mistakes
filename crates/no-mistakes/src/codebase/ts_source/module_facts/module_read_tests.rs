use super::selector_tests::facts;
use super::*;
use std::path::PathBuf;

fn names_of(names: &[String]) -> Vec<&str> {
    names.iter().map(String::as_str).collect()
}

#[test]
fn module_reads_name_the_exports_each_load_may_use() {
    let facts = facts("module-reads.tsx");
    let mut reads: Vec<_> = facts
        .module_reads()
        .into_iter()
        .filter(|read| read.specifier.starts_with("./"))
        .map(|read| (read.specifier, read.names))
        .collect();
    reads.sort();
    let reads: Vec<_> = reads
        .iter()
        .map(|(specifier, names)| (specifier.as_str(), names.as_deref().map(names_of)))
        .collect();
    let default = Some(vec!["default"]);
    assert_eq!(
        reads,
        [
            ("./lazy-block", default.clone()),
            ("./lazy-expression", default.clone()),
            ("./lazy-function", default.clone()),
            ("./local-wrapper", None),
            ("./member", Some(vec!["one"])),
            ("./member-wrapper", None),
            ("./next-dynamic", default),
            ("./next-named", Some(vec!["Chart"])),
            ("./other-react-function", None),
            ("./partly-unused", Some(vec!["used", "used", "nested"])),
            ("./public", Some(vec!["shown"])),
            ("./returned", None),
            ("./tags", Some(vec!["Item", "List"])),
            ("./tags-passed", None),
            ("./type", Some(vec!["Widget"])),
            ("./type-module", None),
            ("./whole", None),
        ]
    );
}

#[test]
fn import_equals_may_read_every_export_beside_a_narrower_require() {
    use no_mistakes_ts_facts::extract::ImportKind;
    let result = analyze_typescript_modules(&TypeScriptModulesOptions {
        root: Some(
            PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                .join("../../fixtures/typescript-module-facts"),
        ),
        files: vec![PathBuf::from("module-reads-import-equals.cts")],
    })
    .unwrap();
    let reads = result.modules[0].facts.module_reads();
    let reads: Vec<_> = reads
        .iter()
        .map(|read| {
            let names = read.names.as_deref().map(names_of);
            (
                read.specifier.as_str(),
                read.kind,
                names,
                read.namespace.as_deref(),
            )
        })
        .collect();
    assert_eq!(
        reads,
        [
            ("./prices", ImportKind::Require, Some(vec!["tax"]), None),
            ("./prices", ImportKind::Require, None, Some("prices")),
            ("./types", ImportKind::Type, None, Some("types")),
        ]
    );
}

/// A file that cannot load a whole module skips the semantic pass, so a
/// spelling the skip does not know would lose an importer. Text such as
/// `require` in a comment only costs the pass and adds no read.
#[test]
fn every_spelling_of_a_module_load_has_the_same_reads_without_the_full_facts() {
    use crate::codebase::ts_source::facts::{collect_ts_facts, TsFactPlan};
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/typescript-module-facts/module-load-spellings");
    let files = crate::codebase::ts_source::discover_visible_paths(&root);
    assert_eq!(files.len(), 12);
    let reads_only = TsFactPlan {
        module_reads: true,
        ..TsFactPlan::default()
    };
    let full = TsFactPlan {
        module_bindings: true,
        ..reads_only
    };
    let (reads_only, full) = (
        collect_ts_facts(&files, reads_only),
        collect_ts_facts(&files, full),
    );
    for file in &files {
        let (short, whole) = (&reads_only[file], &full[file]);
        assert_eq!(short.module_reads, whole.module_reads, "{}", file.display());
        assert!(short.module_bindings.is_none() && whole.module_bindings.is_some());
        let no_reads = [
            "named-only.ts",
            "side-effect.ts",
            "side-effect-comment.ts",
            "empty-import-comment.ts",
        ];
        let no_reads = no_reads.iter().any(|name| file.ends_with(name));
        let loads = |read: &ModuleRead| read.specifier == "./prices";
        assert_eq!(
            !short.module_reads.iter().any(loads),
            no_reads,
            "{}",
            file.display()
        );
    }
}
