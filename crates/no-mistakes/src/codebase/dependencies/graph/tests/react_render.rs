use super::*;

#[test]
fn react_render_edges_cover_empty_and_same_file_children() {
    use crate::codebase::ts_source::facts::{TsFactMap, TsFileFacts};
    use crate::react_traits::report::types::{ComponentFacts, ComponentRef, Environment};

    let root = p("/repo");
    let parent = root.join("src/Parent.tsx");

    assert!(collect_react_render_edges(
        &root,
        None,
        std::slice::from_ref(&parent),
        &crate::codebase::analysis_session::PathInterner::new()
    )
    .is_empty());

    let mut facts = TsFactMap::new();
    facts.insert(
        parent.clone(),
        TsFileFacts {
            react_components: std::sync::Arc::new(vec![ComponentFacts {
                name: "Parent".to_string(),
                file: "src/Parent.tsx".to_string(),
                environment: Environment::Server,
                has_state: false,
                has_props: false,
                passes_props: false,
                uses_memo: false,
                uses_context_provider: false,
                uses_suspense: false,
                fetches: vec![],
                dependencies: vec![],
                children: vec![
                    ComponentRef {
                        name: "Parent".to_string(),
                        file: "src/Parent.tsx".to_string(),
                    },
                    ComponentRef {
                        name: "External".to_string(),
                        file: "/tmp/External.tsx".to_string(),
                    },
                ],
                returns_only_null: false,
                inherited_from_children: None,
            }]),
            ..Default::default()
        },
    );

    assert!(collect_react_render_edges(
        &root,
        Some(&facts),
        &[parent],
        &crate::codebase::analysis_session::PathInterner::new()
    )
    .is_empty());
}
