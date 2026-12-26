use super::test_support::*;
use super::*;
use crate::react_traits::report::types::{AggregatedFacts, ComponentRef, Environment, FetchCall};
use std::collections::HashMap;

fn fixture(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/react-traits-components")
        .join(name)
        .join("fixture")
}

#[test]
fn follows_named_barrels_and_direct_fetch_helpers() {
    let root = fixture("fetch-indirection");
    let results = run_analyze_inner(
        &root,
        &FileConfig {
            frontend_root: Some("src".to_owned()),
            assert_no_fetch: Some(true),
        },
        &["src/View.tsx".to_owned(), "src/index.ts".to_owned()],
        None,
    )
    .unwrap();
    let mut found = results
        .iter()
        .filter(|component| {
            !component.fetches.is_empty()
                || component
                    .inherited_from_children
                    .as_ref()
                    .is_some_and(|traits| traits.has_fetch)
        })
        .map(|component| component.name.as_str())
        .collect::<Vec<_>>();
    found.sort_unstable();
    assert_eq!(found, ["Arrow", "Barrel", "Helper", "Local"]);
    assert_eq!(results.len(), 9);
}

#[test]
fn run_analyze_inner_covers_root_fallback_child_aggregation_and_errors() {
    let root = fixture("nested");
    let file_config = FileConfig {
        frontend_root: Some("app".to_string()),
        assert_no_fetch: None,
    };

    let from_frontend = run_analyze_inner(
        &root,
        &file_config,
        &["components/Parent.tsx".to_string()],
        None,
    )
    .unwrap();
    let parent = from_frontend
        .iter()
        .find(|component| component.name == "default")
        .unwrap();
    assert!(parent
        .inherited_from_children
        .as_ref()
        .is_some_and(|facts| facts.has_fetch));

    let from_root = run_analyze_inner(
        &root,
        &file_config,
        &["app/components/Parent.tsx".to_string()],
        None,
    )
    .unwrap();
    assert!(from_root
        .iter()
        .any(|component| component.name == "default"));

    let default_targets = run_analyze_inner(&root, &file_config, &[], None).unwrap();
    assert!(default_targets
        .iter()
        .any(|component| component.name == "default"));

    let missing = run_analyze_inner(
        &root.join("missing"),
        &file_config,
        &["components/Parent.tsx".to_string()],
        None,
    );
    assert!(missing.is_err());

    let invalid_glob = run_analyze_inner(&root, &file_config, &["[".to_string()], None);
    assert!(invalid_glob.is_err());
}

#[test]
fn run_analyze_accepts_parent_relative_frontend_root_and_child_refs() {
    let fixture_root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/react-traits-usages/parent-relative/fixture");
    let app_root = fixture_root.join("app");
    assert!(run_analyze(&app_root, None, &["Page.tsx".to_string()], None).is_ok());

    let parent_visible_paths = crate::codebase::ts_source::discover_visible_paths(&fixture_root);
    let file_config = FileConfig {
        frontend_root: Some("../web".to_string()),
        assert_no_fetch: None,
    };
    let web_components = run_analyze_inner_from_visible(
        &app_root,
        &file_config,
        &["Page.tsx".to_string()],
        None,
        &parent_visible_paths,
        (&AnalysisSession::disabled(), None, None),
    )
    .unwrap();
    assert!(web_components
        .items
        .iter()
        .any(|component| component.name == "Page"));

    let mut home = component("Home", "Home.tsx");
    home.children = vec![ComponentRef {
        file: "../shared/Button.tsx".to_string(),
        name: "Button".to_string(),
    }];
    let button_path =
        crate::codebase::ts_resolver::normalize_path(&app_root.join("../shared/Button.tsx"));
    let mut button = component("Button", "../shared/Button.tsx");
    button.has_props = true;
    let mut cache = HashMap::from([(button_path, vec![button])]);
    let agg = aggregate_children(&home, &mut cache, &app_root, &mut HashSet::new());
    assert!(agg.has_props);
}

#[test]
fn missing_literal_is_visible_beside_a_matching_glob() {
    let root = fixture("nested");
    let config = FileConfig {
        frontend_root: Some("app".to_string()),
        assert_no_fetch: None,
    };
    let mut targets = vec![
        "components/*.tsx".to_string(),
        "absent/**/*.tsx".to_string(),
    ];
    let files = run_analyze_inner(&root, &config, &targets, None).unwrap();
    assert!(files.iter().any(|component| component.name == "default"));
    targets.push("components/Missing.tsx".to_string());
    let error = run_analyze_inner(&root, &config, &targets, None).unwrap_err();
    assert_eq!(error.to_string(), "not a file: components/Missing.tsx");
}

#[test]
fn run_analyze_inner_rejects_invalid_target_globs() {
    let root = fixture("nested");
    let file_config = FileConfig {
        frontend_root: Some("app".to_string()),
        assert_no_fetch: None,
    };

    let err = run_analyze_inner(&root, &file_config, &["[".to_string()], None).unwrap_err();

    assert!(format!("{err:#}").contains('['));
}

#[test]
fn pass4a_ignored_react_child_does_not_shadow_visible_aggregate_fallback() {
    let fixture = crate::test_support::materialize_gitignore_fixture("pass4a-shadow");
    crate::test_support::git_init(fixture.path());
    crate::test_support::git_add_all(fixture.path());
    let file_config = FileConfig {
        frontend_root: Some("react".to_string()),
        assert_no_fetch: None,
    };

    let report = run_analyze_inner(
        fixture.path(),
        &file_config,
        &["react/**".to_string()],
        None,
    )
    .unwrap();
    let parent = report
        .iter()
        .find(|component| component.file == "react/Parent.tsx")
        .unwrap();

    assert!(parent
        .inherited_from_children
        .as_ref()
        .is_some_and(|facts| facts.has_state));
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

#[test]
fn aggregate_children_skips_repeated_refs_and_unreadable_children() {
    let root = fixture("nested");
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
        ComponentRef {
            file: "app/components/Missing.tsx".to_string(),
            name: "Missing".to_string(),
        },
        ComponentRef {
            file: "app/components/Child.tsx".to_string(),
            name: "NotChild".to_string(),
        },
        ComponentRef {
            file: "../outside.tsx".to_string(),
            name: "Outside".to_string(),
        },
    ];

    let mut child = component("Child", "app/components/Child.tsx");
    child.fetches.push(FetchCall {
        file: child.file.clone(),
        exported_name: None,
        shape: None,
        line: 1,
    });
    let mut cache = HashMap::from([(root.join("app/components/Child.tsx"), vec![child])]);
    let agg = aggregate_children(&parent, &mut cache, &root, &mut HashSet::new());

    assert!(agg.has_fetch);
}

#[test]
fn aggregate_children_skips_children_outside_the_visible_snapshot() {
    let root = fixture("nested");
    let mut parent = component("Parent", "app/components/Parent.tsx");
    parent.children = vec![ComponentRef {
        file: "app/components/Child.tsx".to_string(),
        name: "Child".to_string(),
    }];
    let child = component("Child", "app/components/Child.tsx");
    let child_path = root.join("app/components/Child.tsx");
    let mut cache = HashMap::from([(child_path, vec![child])]);
    let visible = [root.join("app/components/Parent.tsx")]
        .into_iter()
        .collect();

    let agg =
        aggregate_children_from_visible(&parent, &mut cache, &root, &visible, &mut HashSet::new());

    assert_eq!(agg, AggregatedFacts::default());
}

#[test]
fn run_analyze_discovers_the_files_once() {
    let root = fixture("nested");
    let observer = crate::diagnostics::InvocationObserver::new(true);
    crate::diagnostics::with_observer(Some(observer.clone()), || {
        run_analyze(&root, None, &[], None).unwrap()
    });
    assert_eq!(observer.snapshot().work["discovery.roots"], 1);
}

#[test]
fn run_check_discovers_the_files_once() {
    let root = fixture("nested");
    let observer = crate::diagnostics::InvocationObserver::new(true);
    crate::diagnostics::with_observer(Some(observer.clone()), || {
        crate::react_traits::pipeline::check::run_check(&root, None, &[], true).unwrap()
    });
    assert_eq!(observer.snapshot().work["discovery.roots"], 1);
}
