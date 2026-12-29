use super::helpers::{source_dir_matches, source_extensions, source_info, split_dir_base};
use super::*;
use std::collections::HashSet;
use std::path::Path;

fn fixture_root(name: &str) -> PathBuf {
    crate::codebase::ts_resolver::normalize_path(
        &Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/rules/required-companion-imports")
            .join(name),
    )
}

fn file_imports(root: &Path, rel: &str, expected_specifier: &str) -> bool {
    let sources = crate::codebase::rules::source_store_for_files(&[root.join(rel)]);
    let facts =
        crate::codebase::check_facts::collect_check_facts_with_graph_files_playwright_and_sources(
            root,
            Vec::new(),
            Vec::new(),
            crate::codebase::check_facts::CheckFactPlan {
                production_import_paths: std::sync::Arc::new(
                    [root.join(rel)].into_iter().collect(),
                ),
                ..Default::default()
            },
            None,
            sources,
        );
    use crate::codebase::dependencies::graph::TsFactLookup;
    facts
        .get_production_imports(&root.join(rel))
        .unwrap()
        .iter()
        .any(|import| !import.computed && import.specifier == expected_specifier)
}

#[test]
fn strip_source_prefix_requires_path_boundary() {
    let opts = Options {
        strip_source_prefix: "src/".to_string(),
        source_extensions: vec![".tsx".to_string()],
        ..Default::default()
    };
    let extensions = source_extensions(&opts);
    let exclude_basenames = HashSet::new();

    assert_eq!(
        source_info(
            "src-old/Button.tsx",
            &["src-old/Button.tsx".to_string()],
            &opts,
            None,
            &extensions,
            &exclude_basenames,
        )
        .unwrap()
        .import_path,
        "src-old/Button"
    );
    assert_eq!(
        source_info(
            "src/Button.tsx",
            &["src/Button.tsx".to_string()],
            &opts,
            None,
            &extensions,
            &exclude_basenames,
        )
        .unwrap()
        .import_path,
        "Button"
    );
}

#[test]
fn helper_branches_cover_empty_dirs_missing_files_and_extension_normalization() {
    let opts = Options {
        source_extensions: vec!["mts".to_string(), ".mts".to_string()],
        ..Default::default()
    };

    assert!(source_extensions(&Options::default())
        .iter()
        .any(|extension| extension == ".tsx"));
    assert!(source_extensions(&opts)
        .iter()
        .any(|extension| extension == ".mts"));
    assert_eq!(source_extensions(&opts), vec![".mts".to_string()]);
    assert_eq!(
        source_info(
            "src/components/Button.mts",
            &["src/components/Button.mts".to_string()],
            &Options::default(),
            None,
            &source_extensions(&Options::default()),
            &HashSet::new(),
        )
        .unwrap()
        .stem,
        "Button"
    );
    assert!(!source_dir_matches("src/components", "", false));
    assert!(source_dir_matches("src/components", "src/components", true));
    assert!(source_dir_matches(
        "src/components/nested",
        "src/components",
        false
    ));
    assert!(!source_dir_matches(
        "packages/app/src/components",
        "src/components",
        true
    ));
    assert!(!source_dir_matches(
        "packages/app/src/components/nested",
        "src/components",
        false
    ));
    assert!(source_dir_matches(
        "src/components/nested",
        "./src/components",
        false
    ));
    assert!(source_dir_matches(
        "src/components",
        "./ignored/../src/components",
        true
    ));
    assert_eq!(
        split_dir_base("Root.ts"),
        (String::new(), "Root.ts".to_string())
    );
    assert!(!file_imports(
        &fixture_root("fixture"),
        "src/components/DoesNotExist.stories.tsx",
        "@/components/Missing"
    ));
    assert!(!file_imports(
        &fixture_root("fixture"),
        "src/components/Computed.tsx",
        "moduleName"
    ));
}
