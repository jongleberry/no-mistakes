use super::{common_ancestor, glob_includes, scan_base, GlobRule, ImportGlob};
use crate::codebase::dependencies::graph::{DepGraph, EdgeKind, GraphBuildPlan, NodeId};
use crate::codebase::ts_resolver::TsConfig;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

fn build_graph(root: &Path, tsconfig: &TsConfig) -> DepGraph {
    DepGraph::build_with_plan(root, tsconfig, GraphBuildPlan::all()).unwrap()
}

/// Importers whose files differ from Vite on purpose: Vite either rejects the
/// call, scans from the filesystem root, or the call has a form the analyzer
/// cannot read, so the analyzer keeps only what it can prove.
const ANALYZER_FILES: &[(&str, &[&str])] = &[
    ("app/bare-base-positive.ts", &[]),
    ("app/bare-positive.ts", &[]),
    (
        "app/bare-unresolved-negative.ts",
        &["routes/private.ts", "routes/public.ts"],
    ),
    (
        "app/bare-unresolved-positive.ts",
        &["routes/private.ts", "routes/public.ts"],
    ),
    ("app/brace-leading.ts", &[]),
    ("app/brace-range.ts", &[]),
    ("app/option-expression.ts", &[]),
    ("app/option-getter.ts", &[]),
    ("app/option-identifier.ts", &[]),
    ("app/option-method-other.ts", &[]),
    ("app/option-object-identifier.ts", &[]),
    ("app/spread-call.ts", &[]),
    ("app/spread-computed-key.ts", &[]),
    ("app/spread-identifier.ts", &[]),
    ("app/spread-null.ts", &[]),
    ("app/star-bare-positive.ts", &[]),
];

fn glob_targets(graph: &DepGraph, root: &Path, importer: &str) -> BTreeSet<String> {
    graph
        .deps_of(&[NodeId::file(root.join(importer))], None, None)
        .iter()
        .filter(|entry| {
            entry.via.contains(&EdgeKind::Import)
                || entry.via.contains(&EdgeKind::ConditionalDynamicImport)
        })
        .filter_map(|entry| entry.node.as_file())
        .map(|file| {
            file.strip_prefix(root)
                .unwrap()
                .to_string_lossy()
                .into_owned()
        })
        .collect()
}

fn mismatches(fixture_name: &str, with_tsconfig: bool) -> Vec<String> {
    let source = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures")
        .join(fixture_name);
    let fixture = crate::test_support::materialize_saved_fixture(&source);
    let root = fixture.path();
    let tsconfig = if with_tsconfig {
        crate::codebase::ts_resolver::load_tsconfig(&root.join("tsconfig.json")).unwrap()
    } else {
        TsConfig {
            dir: root.to_owned(),
            paths: vec![],
            paths_dir: root.to_owned(),
            base_url: None,
        }
    };
    let graph = build_graph(root, &tsconfig);
    let recorded: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(source.join("vite-expected.json")).unwrap())
            .unwrap();
    let mut wrong = Vec::new();
    for (importer, case) in recorded["cases"].as_object().unwrap() {
        let overridden = ANALYZER_FILES.iter().find(|(name, _)| name == importer);
        let expected: BTreeSet<String> = match (overridden, case.get("files")) {
            (Some((_, files)), _) => files.iter().map(|file| file.to_string()).collect(),
            (None, Some(files)) => files
                .as_array()
                .unwrap()
                .iter()
                .map(|file| file.as_str().unwrap().to_owned())
                .collect(),
            (None, None) => {
                wrong.push(format!(
                    "{importer}: add an analyzer expectation for {case}"
                ));
                continue;
            }
        };
        let actual = glob_targets(&graph, root, importer);
        if actual != expected {
            wrong.push(format!(
                "{importer}: vite/expected {expected:?}, analyzer {actual:?}"
            ));
        }
        let kind = case.get("eager").and_then(serde_json::Value::as_bool);
        let wanted = if kind == Some(true) {
            EdgeKind::Import
        } else {
            EdgeKind::ConditionalDynamicImport
        };
        let deps = graph.deps_of(&[NodeId::file(root.join(importer))], None, None);
        if overridden.is_none()
            && !deps
                .iter()
                .filter(|entry| entry.node.as_file().is_some())
                .all(|entry| entry.via.contains(&wanted))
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
        ],
        paths_dir: PathBuf::from("/r"),
        base_url: None,
    };
    let pick = |pattern: &str| {
        super::expand_alias_glob(&tsconfig, pattern).map(|found| found[0].1.clone())
    };
    assert_eq!(pick("@/routes/*.ts").as_deref(), Some("./src/routes/*.ts"));
    assert_eq!(pick("lib/*.ts").as_deref(), Some("./vendor/lib/*.ts"));
    assert_eq!(pick("exact").as_deref(), Some("./exact/*.ts"));
}
