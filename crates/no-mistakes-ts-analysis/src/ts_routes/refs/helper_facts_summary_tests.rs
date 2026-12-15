use super::tests::route_fixture_source;
use super::*;
use std::collections::HashMap;

#[test]
fn summarizes_basic_route_helper_patterns() {
    let source = route_fixture_source("route-helper-basic.ts");
    let facts = extract_route_ref_facts(&source, "links.ts");
    assert_eq!(facts.route_helpers.len(), 1);
    assert_eq!(facts.route_helpers[0].name, "entityHref");
    assert_eq!(facts.route_helpers[0].patterns, vec!["/prefix/*/suffix/*"]);
}

#[test]
fn summarizes_default_exported_route_helper_patterns() {
    let named = route_fixture_source("route-helper-default-named.ts");
    let facts = extract_route_ref_facts(&named, "entity-href.ts");
    let helpers = facts
        .route_helpers
        .iter()
        .map(|helper| (helper.name.as_str(), helper.patterns.clone()))
        .collect::<HashMap<_, _>>();
    assert_eq!(
        helpers.get("default"),
        Some(&vec!["/entities/*".to_string()])
    );
    assert_eq!(
        helpers.get("entityHref"),
        Some(&vec!["/entities/*".to_string()])
    );

    let anonymous = route_fixture_source("route-helper-default-anonymous.ts");
    let facts = extract_route_ref_facts(&anonymous, "anonymous-href.ts");
    assert_eq!(facts.route_helpers.len(), 1);
    assert_eq!(facts.route_helpers[0].name, "default");
    assert_eq!(facts.route_helpers[0].patterns, vec!["/anonymous/*"]);

    let function_expression = route_fixture_source("route-helper-default-function-expression.ts");
    let facts = extract_route_ref_facts(&function_expression, "function-expression-href.ts");
    assert_eq!(facts.route_helpers.len(), 1);
    assert_eq!(facts.route_helpers[0].name, "default");
    assert_eq!(
        facts.route_helpers[0].patterns,
        vec!["/function-expression/*"]
    );

    let declaration = route_fixture_source("route-helper-default-declaration.ts");
    let facts = extract_route_ref_facts(&declaration, "declaration-href.ts");
    assert!(facts.route_helpers.is_empty());

    let parenthesized_function_expression =
        route_fixture_source("route-helper-default-parenthesized-function.ts");
    let facts = extract_route_ref_facts(
        &parenthesized_function_expression,
        "parenthesized-function-href.ts",
    );
    assert_eq!(facts.route_helpers.len(), 1);
    assert_eq!(facts.route_helpers[0].name, "default");
    assert_eq!(
        facts.route_helpers[0].patterns,
        vec!["/parenthesized-function/*"]
    );

    let nested_parenthesized_function_expression =
        route_fixture_source("route-helper-default-nested-parenthesized-function.ts");
    let facts = extract_route_ref_facts(
        &nested_parenthesized_function_expression,
        "nested-parenthesized-function-href.ts",
    );
    assert_eq!(facts.route_helpers.len(), 1);
    assert_eq!(
        facts.route_helpers[0].patterns,
        vec!["/nested-parenthesized-function/*"]
    );

    let non_helper_expression = route_fixture_source("route-helper-default-non-helper.ts");
    let facts = extract_route_ref_facts(&non_helper_expression, "non-helper-expression.ts");
    assert!(facts.route_helpers.is_empty());

    let default_alias = route_fixture_source("route-helper-default-alias.ts");
    let facts = extract_route_ref_facts(&default_alias, "default-alias-href.ts");
    let helpers = facts
        .route_helpers
        .iter()
        .map(|helper| (helper.name.as_str(), helper.patterns.clone()))
        .collect::<HashMap<_, _>>();
    assert_eq!(
        helpers.get("default"),
        Some(&vec!["/aliased-default/*".to_string()])
    );
    assert_eq!(
        helpers.get("entityHref"),
        Some(&vec!["/aliased-default/*".to_string()])
    );
}

#[test]
fn summarizes_nested_route_helpers_with_suffixes() {
    let source = route_fixture_source("route-helper-nested-suffixes.ts");
    let facts = extract_route_ref_facts(&source, "entity-href.ts");
    let helper = |name: &str| {
        facts
            .route_helpers
            .iter()
            .find(|helper| helper.name == name)
            .map(|helper| helper.patterns.clone())
            .unwrap_or_default()
    };
    assert_eq!(helper("createTopicPathname"), vec!["/*/*"]);
    assert_eq!(helper("topicTagsHref"), vec!["/*/*/tags/*"]);
    assert_eq!(helper("topicHref"), vec!["/*/*", "/*/*/*"]);
}
