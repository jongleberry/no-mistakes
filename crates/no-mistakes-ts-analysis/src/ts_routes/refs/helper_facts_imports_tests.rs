use super::tests::route_fixture_source;
use super::*;

#[test]
fn records_named_reexport_route_helper_imports() {
    let source = route_fixture_source("route-helper-named-reexport.ts");
    let facts = extract_route_ref_facts(&source, "links.ts");
    assert_eq!(
        facts
            .route_helper_imports
            .iter()
            .map(|import| {
                (
                    import.local.as_str(),
                    import.imported.as_str(),
                    import.source.as_str(),
                )
            })
            .collect::<Vec<_>>(),
        vec![
            ("entityHref", "entityHref", "./entity-href"),
            ("renamedHref", "otherHref", "./entity-href"),
        ]
    );
}

#[test]
fn records_star_reexport_route_helper_imports() {
    let source = route_fixture_source("route-helper-star-reexport.ts");
    let facts = extract_route_ref_facts(&source, "links.ts");
    assert_eq!(
        facts
            .route_helper_imports
            .iter()
            .map(|import| {
                (
                    import.local.as_str(),
                    import.imported.as_str(),
                    import.source.as_str(),
                )
            })
            .collect::<Vec<_>>(),
        vec![("*", "*", "./entity-href")]
    );
}

#[test]
fn sorts_route_helper_imports_and_refs_deterministically() {
    let source = route_fixture_source("route-helper-import-sort.tsx");
    let facts = extract_route_ref_facts(&source, "component.tsx");
    assert_eq!(
        facts
            .route_helper_imports
            .iter()
            .map(|import| {
                (
                    import.local.as_str(),
                    import.imported.as_str(),
                    import.source.as_str(),
                )
            })
            .collect::<Vec<_>>(),
        vec![
            ("alphaHref", "alphaHref", "./a"),
            ("betaHref", "betaHref", "./b"),
            ("entityHref", "entityHref", "./entity-href"),
        ]
    );
    assert_eq!(
        facts
            .route_helper_refs
            .iter()
            .map(|route_ref| (route_ref.line, route_ref.callee.as_str()))
            .collect::<Vec<_>>(),
        vec![(5, "alphaHref"), (5, "betaHref"), (6, "entityHref")]
    );
}

#[test]
fn records_route_helper_calls_inside_url_wrappers() {
    let source = route_fixture_source("route-helper-url-wrappers.tsx");
    let facts = extract_route_ref_facts(&source, "component.tsx");
    assert_eq!(
        facts
            .route_helper_refs
            .iter()
            .map(|route_ref| route_ref.callee.as_str())
            .collect::<Vec<_>>(),
        vec!["entityHref", "entityHref", "entityHref", "entityHref"]
    );
}

#[test]
fn records_route_helper_calls_inside_type_wrappers() {
    let source = route_fixture_source("route-helper-type-wrappers.ts");
    let facts = extract_route_ref_facts(&source, "component.ts");
    assert_eq!(
        facts
            .route_helper_refs
            .iter()
            .map(|route_ref| route_ref.callee.as_str())
            .collect::<Vec<_>>(),
        vec!["entityHref", "entityHref", "entityHref"]
    );
}

#[test]
fn records_namespace_helper_calls_in_route_contexts() {
    let source = route_fixture_source("route-helper-namespace-context.tsx");
    let facts = extract_route_ref_facts(&source, "component.tsx");
    assert_eq!(
        facts
            .route_helper_refs
            .iter()
            .map(|route_ref| route_ref.callee.as_str())
            .collect::<Vec<_>>(),
        vec!["links.entityHref", "links.topicHref"]
    );
    assert_eq!(facts.route_helper_imports[0].imported, "*");
}
