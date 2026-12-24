use super::*;
use crate::codebase::analysis_session::AnalysisSession;

#[test]
fn prerequisite_failure_preserves_legacy_error_and_partial_consumer() {
    let file = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/queue-ast-hop/partial-failures/fixture/src/broken.ts");
    assert!(file.exists());
    let invoke =
        |session: Option<&AnalysisSession>| accept(session, &[(file.clone(), "invalid source")]);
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
    let mut parent = shared
        .ts
        .iter()
        .find_map(|(path, file)| {
            if !path.ends_with("app/components/Parent.tsx") {
                return None;
            }
            file.react.as_ref()?.components.first().cloned()
        })
        .unwrap();
    assert!(!parent.children.is_empty());
    parent.children.extend(parent.children.clone());
    parent
        .children
        .push(crate::react_traits::report::types::ComponentRef {
            file: "../outside.tsx".to_string(),
            name: "Outside".to_string(),
        });
    let sources = source_index(&shared);
    let failures = child_failures(&parent, &root, &sources);
    assert_eq!(failures.len(), 1);
    assert!(failures[0].0.ends_with("Child.tsx"));
    assert!(child_failures(&parent, &root, &HashMap::new()).is_empty());
}

#[test]
fn child_prerequisites_resolve_parent_relative_child_refs() {
    let app_root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/react-traits-usages/parent-relative/fixture/app");
    let button_path = crate::codebase::ts_source::normalize_discovery_path(
        &app_root.join("../shared/Button.tsx"),
    );
    let mut shared = crate::codebase::check_facts::CheckFactMap::default();
    shared.ts.insert(
        button_path.clone(),
        std::sync::Arc::new(crate::codebase::check_facts::CheckFileFacts {
            parse_error: Some("button parse error".to_string()),
            ..Default::default()
        }),
    );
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
        unresolved_children: Vec::new(),
        inherited_from_children: None,
    };
    let sources = source_index(&shared);
    let failures = child_failures(&parent, &app_root, &sources);
    assert_eq!(failures, vec![(button_path, "button parse error")]);
}
