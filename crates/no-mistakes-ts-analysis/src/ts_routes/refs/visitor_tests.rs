use super::tests::route_fixture_source;
use super::*;

fn facts(name: &str) -> RouteRefFacts {
    extract_route_ref_facts(&route_fixture_source(name), name)
}

fn routes(facts: &RouteRefFacts) -> Vec<(&str, u32)> {
    facts
        .route_refs
        .iter()
        .map(|found| (found.pattern.as_str(), found.line))
        .collect()
}

fn helper_calls(facts: &RouteRefFacts) -> Vec<(&str, u32)> {
    facts
        .route_helper_refs
        .iter()
        .map(|found| (found.callee.as_str(), found.line))
        .collect()
}

#[test]
fn route_references_are_found_inside_every_form_once_and_in_source_order() {
    assert_eq!(
        routes(&facts("refs-walk-forms.tsx")),
        [
            ("/try", 7),
            ("/catch", 9),
            ("/finally", 11),
            ("/switch", 15),
            ("/switch-default", 18),
            ("/for", 20),
            ("/for-of", 21),
            ("/for-in", 22),
            ("/while", 23),
            ("/do", 24),
            ("/void", 26),
            ("/new-promise", 27),
            ("/on-success", 28),
            ("/optional", 29),
            ("/array", 30),
            ("/object", 31),
            ("/prop", 32),
            ("/template", 33),
            ("/inline-handler", 34),
            ("/api/awaited", 38),
            ("/api/awaited-member", 39),
            ("/class-field", 43),
            ("/class-method", 45),
            ("/static-block", 48),
            ("/namespace", 53),
        ]
    );
}

#[test]
fn a_binding_of_any_scope_shadows_a_route_reference_only_inside_it() {
    assert_eq!(
        routes(&facts("refs-walk-forms-shadowed.tsx")),
        [
            ("/after-scopes", 63),
            ("/after-scopes-redirect", 64),
            ("/after-scopes-axios", 65),
        ]
    );
}

#[test]
fn route_helper_calls_are_found_inside_every_form_once() {
    let lines = [
        8, 10, 12, 16, 19, 21, 22, 23, 24, 25, 27, 28, 29, 30, 31, 32, 33, 34, 35, 39, 41, 44, 49,
        54, 61,
    ];
    assert_eq!(
        helper_calls(&facts("helper-walk-forms.tsx")),
        lines.map(|line| ("to", line))
    );
}

#[test]
fn a_binding_of_any_scope_shadows_a_route_helper_only_inside_it() {
    assert_eq!(
        helper_calls(&facts("helper-walk-forms-shadowed.tsx")),
        [
            ("to", 61),
            ("path", 71),
            ("site", 72),
            ("path", 79),
            ("site", 80),
            ("path", 98),
            ("site", 99),
            ("site", 110),
            ("path", 117),
            ("path", 121),
        ]
    );
}
