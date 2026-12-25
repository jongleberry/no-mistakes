use super::*;
use crate::codebase::analysis_session::AnalysisSession;

#[test]
fn prerequisite_failure_preserves_legacy_error_and_partial_consumer() {
    let file = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/queue-ast-hop/partial-failures/fixture/src/broken.ts");
    assert!(file.exists());
    let unread = Unread::syntax("invalid source");
    let invoke = |session: Option<&AnalysisSession>| accept(session, &[(file.clone(), &unread)]);
    let session = AnalysisSession::disabled();
    for error in [
        invoke(None).unwrap_err(),
        invoke(Some(&session)).unwrap_err(),
    ] {
        assert!(error.to_string().contains("failed to parse"));
        assert!(error.to_string().contains("invalid source"));
        assert!(error.to_string().contains(&file.display().to_string()));
    }
    assert!(session.check_failures().is_empty());
    session.enable_partial_checks();
    assert!(!invoke(Some(&session)).unwrap());
    let failures = session.check_failures();
    assert_eq!(failures.len(), 1);
    assert_eq!(failures[0].consumer, "assert-no-fetch");
    assert_eq!(failures[0].file.as_ref(), Some(&file));
    assert!(failures[0].message.contains("invalid source"));
}

#[test]
fn child_prerequisites_tolerate_duplicate_references_and_unprepared_children() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/react-traits-components/partial-prerequisites/fixture");
    let shared = crate::codebase::check_facts::collect_check_facts(
        &root,
        crate::codebase::ts_source::discover_visible_paths(&root),
        crate::codebase::check_facts::CheckFactPlan {
            react: true,
            ..Default::default()
        },
    );
    let session = AnalysisSession::disabled();
    let imports = crate::codebase::import_lookup::ImportSources::from_visible(
        &root,
        shared.files(),
        &session,
        None,
    )
    .unwrap();
    let file_cache = shared
        .ts
        .iter()
        .filter_map(|(path, file)| {
            let path = crate::codebase::ts_source::normalize_discovery_path(path);
            let components = crate::react_traits::analyze::link::link_components(
                &file.react.as_ref()?.components,
                &root,
                &path,
                &imports.lookup(&session),
            );
            Some((path, std::sync::Arc::new(components)))
        })
        .collect::<HashMap<_, _>>();
    let child_path_index = super::super::child_path_index(&root, &file_cache);
    let unread = shared
        .ts
        .iter()
        .filter_map(|(path, file)| {
            let path = crate::codebase::ts_source::normalize_discovery_path(path);
            Some((path, Unread::syntax(file.parse_error.as_ref()?)))
        })
        .collect::<HashMap<_, _>>();
    let mut parent = file_cache
        .iter()
        .find(|(path, _)| path.ends_with("app/components/Parent.tsx"))
        .unwrap()
        .1[0]
        .clone();
    assert!(!parent.children.is_empty());
    parent.children.extend(parent.children.clone());
    parent
        .children
        .push(crate::react_traits::report::types::ComponentRef {
            file: "../outside.tsx".to_string(),
            name: "Outside".to_string(),
        });
    let failures = child_failures(&parent, &root, &file_cache, &child_path_index, &unread);
    assert_eq!(failures.len(), 1);
    assert!(failures[0].0.ends_with("Child.tsx"));
    let none = HashMap::new();
    assert!(child_failures(&parent, &root, &file_cache, &child_path_index, &none).is_empty());
}

#[test]
fn child_prerequisites_resolve_parent_relative_child_refs() {
    let app_root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/react-traits-usages/parent-relative/fixture/app");
    let button_path = crate::codebase::ts_source::normalize_discovery_path(
        &app_root.join("../shared/Button.tsx"),
    );
    let error = Unread::syntax("button parse error");
    let unread = HashMap::from([(button_path.clone(), error.clone())]);
    let parent = crate::react_traits::report::types::ComponentFacts {
        name: "Home".to_string(),
        file: "Home.tsx".to_string(),
        environment: crate::react_traits::report::types::Environment::Shared,
        has_state: false,
        has_props: false,
        passes_props: false,
        uses_memo: false,
        uses_context_provider: false,
        uses_suspense: false,
        fetches: Vec::new(),
        dependencies: Vec::new(),
        children: vec![crate::react_traits::report::types::ComponentRef {
            file: "../shared/Button.tsx".to_string(),
            name: "Button".to_string(),
        }],
        returns_only_null: false,
        rendered: Vec::new(),
        followed: Default::default(),
        locals: Default::default(),
        import_specifiers: Default::default(),
        inherited_from_children: None,
    };
    let failures = child_failures(
        &parent,
        &app_root,
        &HashMap::new(),
        &HashMap::new(),
        &unread,
    );
    assert_eq!(failures, vec![(button_path, &error)]);
}
