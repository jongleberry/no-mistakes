use super::*;
use crate::codebase::analysis_session::AnalysisSession;
use crate::codebase::check_facts::{CheckFactMap, CheckFileFacts};
use crate::codebase::import_lookup::ImportSources;
use crate::react_traits::analyze::file::FileAnalysis;
use crate::react_traits::report::types::{ComponentRef, Environment, FetchCall};

mod suppression;

#[test]
fn prepared_fetch_indirection_keeps_source_locations_and_hides_reexports() {
    let root = fixture("fetch-indirection");
    let shared = crate::codebase::check_facts::collect_check_facts(
        &root,
        crate::codebase::ts_source::discover_visible_paths(&root),
        crate::codebase::check_facts::CheckFactPlan {
            react: true,
            ..Default::default()
        },
    );
    let config = FileConfig {
        frontend_root: Some("src".into()),
        assert_no_fetch: Some(true),
    };
    let targets = ["src/View.tsx".into(), "src/index.ts".into()];
    let dynamic = ["src/Mutable.tsx".into(), "src/Stable.tsx".into()];
    let partial = analyze_reported(&root, &config, &dynamic, &shared).unwrap();
    assert_eq!(partial.incomplete_files.len(), 2);
    assert_eq!(partial.incomplete_files[0].file, "src/Mutable.tsx");
    let fetching = partial
        .items
        .iter()
        .filter(|row| !row.fetches.is_empty())
        .map(|row| row.name.as_str())
        .collect::<Vec<_>>();
    assert_eq!(fetching, ["Missing"]);
    let session = AnalysisSession::disabled();
    session.enable_partial_checks();
    let checked = with_session(&root, &config, &dynamic, &shared, Some(&session)).unwrap();
    assert!(checked
        .iter()
        .filter(|row| row.facts.name != "Missing")
        .all(|row| row.facts.fetches.is_empty()));
    assert_eq!(session.check_failures().len(), 2);
    let rows = with_session(&root, &config, &targets, &shared, None).unwrap();
    assert_eq!(rows.len(), 9);
    let barrel = rows.iter().find(|row| row.facts.name == "Barrel").unwrap();
    assert_eq!(
        barrel.inherited_fetch_locations,
        [("src/Leaf.tsx".to_string(), 2)]
    );
    let helper = rows.iter().find(|row| row.facts.name == "Helper").unwrap();
    assert_eq!(helper.facts.fetches[0].line, 9);
    let report = analyze(&root, &config, &targets, &shared).unwrap();
    assert_eq!(report.len(), rows.len());
    assert!(report.iter().any(|row| row.name == "Barrel"
        && row
            .inherited_from_children
            .as_ref()
            .is_some_and(|facts| facts.has_fetch)));
}

fn analyze(
    root: &Path,
    file_config: &FileConfig,
    targets: &[String],
    shared: &CheckFactMap,
) -> Result<Vec<ComponentFacts>> {
    analyze_reported(root, file_config, targets, shared).map(|reported| reported.items)
}

fn analyze_reported(
    root: &Path,
    file_config: &FileConfig,
    targets: &[String],
    shared: &CheckFactMap,
) -> Result<Reported<ComponentFacts>> {
    let session = AnalysisSession::disabled();
    let imports = ImportSources::from_visible(root, &shared.files, &session, None)?;
    let resolution = imports.inputs(&session);
    run_analyze_inner_with_facts(root, file_config, targets, shared, &resolution)
}

fn with_session(
    root: &Path,
    file_config: &FileConfig,
    targets: &[String],
    shared: &CheckFactMap,
    partial: Option<&AnalysisSession>,
) -> Result<Vec<PreparedComponentFacts>> {
    let session = AnalysisSession::disabled();
    let imports = ImportSources::from_visible(root, &shared.files, &session, None)?;
    let resolution = imports.inputs(&session);
    run_with_session(root, file_config, targets, shared, partial, &resolution)
}

fn fixture(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/react-traits-components")
        .join(name)
        .join("fixture")
}

fn component(name: &str, file: &str) -> ComponentFacts {
    ComponentFacts {
        name: name.to_string(),
        file: file.to_string(),
        environment: Environment::Shared,
        has_state: false,
        has_props: false,
        passes_props: false,
        uses_memo: false,
        uses_context_provider: false,
        uses_suspense: false,
        fetches: Vec::new(),
        dependencies: Vec::new(),
        children: Vec::new(),
        returns_only_null: false,
        rendered: Vec::new(),
        followed: Default::default(),
        locals: Default::default(),
        import_specifiers: Default::default(),
        inherited_from_children: None,
    }
}

fn facts(entries: Vec<(PathBuf, Vec<ComponentFacts>)>) -> CheckFactMap {
    CheckFactMap {
        files: entries.iter().map(|(path, _)| path.clone()).collect(),
        ts: entries
            .into_iter()
            .map(|(path, components)| {
                (
                    path,
                    std::sync::Arc::new(CheckFileFacts {
                        react: Some(
                            FileAnalysis {
                                forwards: Vec::new(),
                                components: components.into(),
                            }
                            .into(),
                        ),
                        ..CheckFileFacts::default()
                    }),
                )
            })
            .collect::<crate::codebase::ts_source::FileIdMap<_>>(),
        stats: Default::default(),
        ..Default::default()
    }
}

#[test]
fn run_analyze_inner_with_facts_uses_root_matches_and_cached_children() {
    let root = fixture("nested");
    let parent_path = root.join("app/components/Parent.tsx");
    let child_path = root.join("app/components/Child.tsx");
    let mut parent = component("Parent", "app/components/Parent.tsx");
    parent.children = vec![
        ComponentRef {
            file: "app/components/Child.tsx".to_string(),
            name: "Child".to_string(),
        },
        ComponentRef {
            file: "app/components/Child.tsx".to_string(),
            name: "Child".to_string(),
        },
    ];
    let mut child = component("Child", "app/components/Child.tsx");
    child.fetches.push(FetchCall {
        file: child.file.clone(),
        exported_name: None,
        shape: None,
        line: 1,
    });
    let shared = facts(vec![(parent_path, vec![parent]), (child_path, vec![child])]);
    let file_config = FileConfig {
        frontend_root: Some("app".to_string()),
        assert_no_fetch: None,
    };

    let results = analyze(
        &root,
        &file_config,
        &["app/components/Parent.tsx".to_string()],
        &shared,
    )
    .unwrap();

    let parent = results
        .iter()
        .find(|component| component.name == "Parent")
        .unwrap();
    assert!(parent
        .inherited_from_children
        .as_ref()
        .is_some_and(|agg| agg.has_fetch));
}

#[test]
fn run_analyze_inner_with_facts_uses_default_targets_and_exact_child_paths() {
    let root = fixture("nested");
    let parent_path = root.join("app/components/Parent.tsx");
    let child_path = root.join("app/components/Child.tsx");
    let mut parent = component("Parent", "app/components/Parent.tsx");
    parent.children = vec![ComponentRef {
        file: child_path.to_string_lossy().to_string(),
        name: "Child".to_string(),
    }];
    let mut child = component("Child", child_path.to_string_lossy().as_ref());
    child.has_state = true;
    let shared = facts(vec![(parent_path, vec![parent]), (child_path, vec![child])]);
    let file_config = FileConfig {
        frontend_root: Some("app".to_string()),
        assert_no_fetch: None,
    };

    let results = analyze(&root, &file_config, &[], &shared).unwrap();

    let parent = results
        .iter()
        .find(|component| component.name == "Parent")
        .unwrap();
    assert!(parent
        .inherited_from_children
        .as_ref()
        .is_some_and(|agg| agg.has_state));

    let mut parent_dot = component("Parent", "app/components/Parent.tsx");
    parent_dot.children = vec![ComponentRef {
        file: "./app/components/Child.tsx".to_string(),
        name: "Child".to_string(),
    }];
    let mut child_dot = component("Child", "app/components/Child.tsx");
    child_dot.has_state = true;
    let shared_dot = facts(vec![
        (root.join("app/components/Parent.tsx"), vec![parent_dot]),
        (root.join("app/components/Child.tsx"), vec![child_dot]),
    ]);
    let session_results = with_session(&root, &file_config, &[], &shared_dot, None).unwrap();
    let session_parent = session_results
        .iter()
        .find(|item| item.facts.name == "Parent")
        .unwrap();
    assert!(session_parent
        .facts
        .inherited_from_children
        .as_ref()
        .is_some_and(|agg| agg.has_state));
}

#[test]
fn run_analyze_inner_with_facts_covers_fallback_missing_cache_and_errors() {
    let root = fixture("nested");
    let file_config = FileConfig {
        frontend_root: Some("app".to_string()),
        assert_no_fetch: None,
    };
    let mut shared = facts(Vec::new());
    shared.files.push(root.join("app/components/Child.tsx"));

    let missing_cache = analyze(
        &root,
        &file_config,
        &["app/components/Child.tsx".to_string()],
        &shared,
    )
    .unwrap();
    assert!(missing_cache.is_empty());

    let fallback = analyze(
        &root,
        &file_config,
        &["components/Parent.tsx".to_string()],
        &shared,
    )
    .unwrap();
    assert!(fallback.is_empty());

    let missing_frontend = analyze(
        &root.join("missing"),
        &file_config,
        &["components/Parent.tsx".to_string()],
        &shared,
    );
    assert!(missing_frontend.is_err());

    let bad_file = root.join("app/components/Child.tsx");
    let mut bad_facts = facts(Vec::new());
    bad_facts.files.push(bad_file.clone());
    bad_facts.ts.insert(
        bad_file,
        CheckFileFacts {
            parse_error: Some("syntax error".to_string()),
            ..CheckFileFacts::default()
        }
        .into(),
    );
    let unread = analyze_reported(
        &root,
        &file_config,
        &["app/components/Child.tsx".to_string()],
        &bad_facts,
    )
    .unwrap();
    assert!(unread.items.is_empty());
    assert_eq!(unread.unjudged_files, ["app/components/Child.tsx"]);
    assert_eq!(unread.incomplete_files[0].message, "syntax error");
}
