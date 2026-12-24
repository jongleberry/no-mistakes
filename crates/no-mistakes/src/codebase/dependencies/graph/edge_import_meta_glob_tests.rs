use super::{common_ancestor, glob_includes, scan_base, GlobRule, ImportGlob};
use crate::codebase::dependencies::graph::{DepGraph, EdgeKind, GraphBuildPlan, NodeId};
use crate::codebase::ts_resolver::TsConfig;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

fn build_graph(root: &Path, tsconfig: &TsConfig) -> DepGraph {
    DepGraph::build_with_plan(root, tsconfig, GraphBuildPlan::all()).unwrap()
}

/// Importers whose analyzer result is empty on purpose: Vite rejects the call,
/// scans from the filesystem root, or the call has an unreadable form.
const ANALYZER_EMPTY: &[&str] = &[
    "app/argument-spread.ts", "app/bare-base-positive.ts", "app/bare-positive.ts",
    "app/bare-unresolved-negative.ts", "app/bare-unresolved-negative-eager.ts",
    "app/brace-leading.ts", "app/brace-range.ts", "app/extglob-at.ts", "app/extglob-not.ts",
    "app/extglob-plus.ts", "app/extglob-question.ts", "app/extglob-star.ts",
    "app/option-case-insensitive.ts", "app/option-getter.ts", "app/option-identifier.ts",
    "app/option-import-identifier.ts", "app/option-method-other.ts",
    "app/option-object-identifier.ts", "app/option-query-identifier.ts",
    "app/option-query-object-identifier.ts", "app/option-unknown-identifier.ts",
    "app/spread-call.ts", "app/spread-identifier.ts", "app/star-bare-positive.ts"
];

/// Importers with non-empty analyzer overrides (unknowns are also computed).
const ANALYZER_FILES: &[(&str, &[&str])] = &[
    ("app/bare-positive-negative.ts", &["routes/public.ts"]),
    ("app/bare-positive-with-pattern.ts", &["routes/private.ts", "routes/public.ts"]),
    ("app/bare-unresolved-positive.ts", &["routes/private.ts", "routes/public.ts"]),
    ("app/option-computed-key.ts", &["routes/public.ts"]),
    ("app/option-unknown-literal.ts", &["routes/public.ts"]),
    ("app/route-group.ts", &["(marketing)/page.ts"]),
];

/// A key that could be `base` keeps the files the patterns match from the
/// importer's directory, and the call is also computed.
const UNREADABLE_KEY: &str = "app/spread-computed-key.ts";

fn fixture_dir(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures").join(name)
}

fn glob_targets(graph: &DepGraph, root: &Path, importer: &str) -> BTreeSet<String> {
    graph
        .deps_of(&[NodeId::file(root.join(importer))], Some(1), None)
        .iter()
        .filter(|e| e.via.contains(&EdgeKind::Import) || e.via.contains(&EdgeKind::ConditionalDynamicImport))
        .filter_map(|e| e.node.as_file())
        .map(|f| f.strip_prefix(root).unwrap().to_string_lossy().into_owned())
        .collect()
}

fn mismatches(fixture_name: &str, with_tsconfig: bool) -> Vec<String> {
    let source = fixture_dir(fixture_name);
    let fixture = crate::test_support::materialize_saved_fixture(&source);
    compare_with_vite(&source, fixture.path(), with_tsconfig)
}

fn compare_with_vite(source: &Path, root: &Path, with_tsconfig: bool) -> Vec<String> {
    let tsconfig = if with_tsconfig {
        crate::codebase::ts_resolver::load_tsconfig(&root.join("tsconfig.json")).unwrap()
    } else {
        TsConfig { dir: root.to_owned(), paths_dir: root.to_owned(), ..Default::default() }
    };
    let graph = build_graph(root, &tsconfig);
    let recorded: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(source.join("vite-expected.json")).unwrap())
            .unwrap();
    let cases = recorded["cases"].as_object().unwrap();
    let mut wrong = Vec::new();
    for (importer, case) in cases {
        let overridden = ANALYZER_FILES
            .iter()
            .find(|(name, _)| name == importer)
            .map(|(_, files)| *files)
            .or_else(|| ANALYZER_EMPTY.contains(&importer.as_str()).then_some(&[][..]));
        let expected: BTreeSet<String> = match (overridden, case.get("files")) {
            (Some(files), _) => files.iter().map(|file| file.to_string()).collect(),
            (None, _) if importer == UNREADABLE_KEY => {
                cases.keys().filter(|name| *name != importer).cloned().collect()
            }
            (None, Some(files)) => files.as_array().unwrap().iter().map(|f| f.as_str().unwrap().to_owned()).collect(),
            (None, None) => {
                wrong.push(format!("{importer}: add an analyzer expectation for {case}"));
                continue;
            }
        };
        let actual = glob_targets(&graph, root, importer);
        if actual != expected {
            wrong.push(format!("{importer}: vite/expected {expected:?}, analyzer {actual:?}"));
        }
        let wanted = if case.get("eager").and_then(serde_json::Value::as_bool) == Some(true) {
            EdgeKind::Import
        } else {
            EdgeKind::ConditionalDynamicImport
        };
        let deps = graph.deps_of(&[NodeId::file(root.join(importer))], Some(1), None);
        if overridden.is_none()
            && importer != UNREADABLE_KEY
            && !deps.iter().filter(|e| e.node.as_file().is_some()).all(|e| e.via.contains(&wanted))
        {
            wrong.push(format!("{importer}: load kind is not {wanted:?}"));
        }
    }
    wrong
}

#[test]
fn import_meta_glob_matches_the_files_vite_imports() {
    let wrong = mismatches("import-meta-glob-vite", false);
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn import_meta_glob_ignores_catch_all_alias_for_bare_patterns() {
    let wrong = mismatches("import-meta-glob-vite-star", true);
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn rules_root_at_their_base_and_negative_rules_skip_dot_files_too() {
    let rule = |pattern: &str, negative| GlobRule {
        base: PathBuf::from("/r"),
        matcher: ImportGlob::new(pattern).unwrap(),
        negative,
    };
    let rules = [rule("*.ts", false), rule("private.ts", true)];
    assert!(glob_includes(&rules, Path::new("/r/a.ts"), false));
    assert!(!glob_includes(&rules, Path::new("/r/private.ts"), false));
    assert!(!glob_includes(&rules, Path::new("/r/.dot.ts"), false));
    assert!(glob_includes(&rules, Path::new("/r/.dot.ts"), true));
    assert!(!glob_includes(&rules, Path::new("/other/a.ts"), false));
}

#[test]
fn scan_base_and_common_ancestor_follow_picomatch() {
    let root = Path::new("/r");
    assert_eq!(scan_base(root, "routes/*.ts"), Path::new("/r/routes"));
    assert_eq!(scan_base(root, "routes/{a,b}.ts"), Path::new("/r/routes"));
    assert_eq!(scan_base(root, "routes/public.ts"), Path::new("/r/routes"));
    assert_eq!(scan_base(root, "a.b/x.ts"), root);
    assert_eq!(scan_base(root, "**/x.ts"), root);
    let bases = [PathBuf::from("/r/a"), PathBuf::from("/r/b")];
    assert_eq!(common_ancestor(&bases), Some(PathBuf::from("/r")));
    let apart = [PathBuf::from("/x"), PathBuf::from("/y")];
    assert_eq!(common_ancestor(&apart), Some(PathBuf::from("/")));
    assert_eq!(common_ancestor(&[]), None);
}

#[test]
fn alias_patterns_prefer_the_longest_prefix_and_exact_names() {
    let tsconfig = TsConfig {
        dir: PathBuf::from("/r"),
        paths: vec![
            ("*".to_owned(), vec!["./vendor/*".to_owned()]),
            ("@/*".to_owned(), vec!["./src/*".to_owned()]),
            ("exact".to_owned(), vec!["./exact/*.ts".to_owned()]),
            ("~posts/*".to_owned(), vec!["./app/[slug]/posts/*".to_owned()]),
            ("~page".to_owned(), vec!["./app/[slug]/page.ts".to_owned()]),
        ],
        paths_dir: PathBuf::from("/r"),
        base_url: None,
    };
    let pick = |pattern: &str| {
        let (directory, name) = super::expand_alias_glob(&tsconfig, pattern)?.remove(0);
        Some((crate::codebase::ts_resolver::normalize_path(&directory), name))
    };
    let found = |directory: &str, name: &str| Some((directory.into(), name.to_owned()));
    assert_eq!(pick("@/routes/*.ts"), found("/r/src", "routes/*.ts"));
    assert_eq!(pick("lib/*.ts"), found("/r/vendor", "lib/*.ts"));
    assert_eq!(pick("exact"), found("/r/exact", "*.ts"));
    // The folders of a target are paths, so only the written pattern is a glob.
    assert_eq!(pick("~posts/[ab].ts"), found("/r/app/[slug]/posts", "[ab].ts"));
    assert_eq!(pick("~page"), found("/r/app/[slug]", "page.ts"));
}

#[test]
fn negative_double_star_rules_do_not_depend_on_a_dot_directory_above_the_root() {
    let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/import-meta-glob-vite");
    let destination = tempfile::Builder::new().prefix(".dot").tempdir().unwrap();
    let fixture = crate::test_support::materialize_saved_fixture_into(&source, destination);
    let wrong = compare_with_vite(&source, fixture.path(), false);
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn graph_deduplicates_two_unresolved_aliases_in_one_glob_call() {
    let source = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/import-meta-glob-alias-workspace");
    let fixture = crate::test_support::materialize_saved_fixture(&source);
    let root = crate::codebase::ts_resolver::normalize_path(fixture.path());
    let tsconfig =
        crate::codebase::ts_resolver::load_tsconfig(&root.join("packages/app/tsconfig.json"))
            .unwrap();
    let graph = build_graph(&root, &tsconfig);
    let file = root.join("packages/app/src/unresolvable-pair.ts");
    assert_eq!(
        graph.unresolved_glob_aliases(&file),
        [("~missing-a/*.ts".to_owned(), 1), ("~missing-b/*.ts".to_owned(), 1)]
    );
}

#[test]
fn glob_alias_targets_start_from_base_url_when_there_is_one() {
    let source = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/import-meta-glob-alias-base-url");
    for (folder, expected) in [
        ("with-base-url", "src/api/below-base-url.ts"),
        ("without-base-url", "api/beside-tsconfig.ts"),
    ] {
        let root = crate::codebase::ts_resolver::normalize_path(&source.join(folder));
        let tsconfig =
            crate::codebase::ts_resolver::load_tsconfig(&root.join("tsconfig.json")).unwrap();
        let graph = build_graph(&root, &tsconfig);
        let dependencies: Vec<_> = graph
            .deps_of(&[NodeId::file(root.join("src/main.ts"))], None, None)
            .into_iter()
            .map(|entry| entry.node)
            .collect();
        assert_eq!(dependencies, [NodeId::file(root.join(expected))], "{folder}");
    }
}
