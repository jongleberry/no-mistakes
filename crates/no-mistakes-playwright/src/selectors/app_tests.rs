use crate::selectors::{
    compile_selector_regexes, compile_selector_regexes_with_html_ids, extract_app_selectors,
    extract_app_selectors_with_regexes, AppSelector, AppSelectorValue, SelectorMatcher,
};
use crate::test_support::fixture_source;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

fn attrs() -> Vec<String> {
    vec!["data-testid".to_string(), "data-pw".to_string()]
}

fn component_attrs() -> BTreeMap<String, String> {
    BTreeMap::new()
}

#[test]
fn extracts_static_jsx_selectors() {
    let source = fixture_source(&["ast-snippets", "selectors", "static-jsx.tsx"]);
    let selectors = extract_app_selectors(
        Path::new("app/page.tsx"),
        &source,
        &attrs(),
        &component_attrs(),
    )
    .unwrap();
    let mut values: Vec<String> = selectors.iter().map(AppSelector::display_value).collect();
    values.sort();
    assert_eq!(values, vec!["delete", "publish", "save"]);
}

#[test]
fn extracts_template_and_unsupported_jsx_selectors() {
    let source = fixture_source(&["ast-snippets", "selectors", "template-and-unsupported.tsx"]);
    let selectors = extract_app_selectors(
        Path::new("app/page.tsx"),
        &source,
        &attrs(),
        &component_attrs(),
    )
    .unwrap();
    assert!(selectors
        .iter()
        .any(|selector| selector.display_value() == "user-${id}"));
    assert!(selectors.iter().any(AppSelector::unsupported_dynamic));
}

#[test]
fn maps_component_selector_attributes_to_dom_attributes() {
    let mut component_attributes = BTreeMap::new();
    component_attributes.insert("dataPw".to_string(), "data-pw".to_string());
    let selectors = extract_app_selectors(
        Path::new("app/page.tsx"),
        r#"
        export function Page() {
            return <>
                <SaveButton dataPw="save" />
                <_SaveButton dataPw="private" />
                <$SaveButton dataPw="dollar" />
                <UI.Button dataPw="publish" />
                <button dataPw="ignored" />
                <custom-element dataPw="ignored-custom" />
                <SaveButton data-pw="legacy" />
                <SaveButton {...props} />
            </>;
        }
        "#,
        &attrs(),
        &component_attributes,
    )
    .unwrap();

    let values: BTreeSet<(String, String)> = selectors
        .iter()
        .map(|selector| (selector.attribute.clone(), selector.display_value()))
        .collect();
    assert_eq!(
        values,
        BTreeSet::from([
            ("data-pw".to_string(), "legacy".to_string()),
            ("data-pw".to_string(), "dollar".to_string()),
            ("data-pw".to_string(), "publish".to_string()),
            ("data-pw".to_string(), "private".to_string()),
            ("data-pw".to_string(), "save".to_string()),
        ])
    );
}

#[test]
fn extracts_html_ids_when_enabled() {
    let regexes = compile_selector_regexes_with_html_ids(
        &["data-testid".to_string()],
        &BTreeMap::new(),
        true,
    );
    let app_selectors = extract_app_selectors_with_regexes(
        Path::new("app/page.tsx"),
        r#"
        export function Page({ id }) {
            return <>
                <button id="save" />
                <button id={`user-${id}`} />
                <button data-testid="publish" />
                <CustomWidget id="internal" />
            </>;
        }
        "#,
        &regexes,
    )
    .unwrap();
    let values: BTreeSet<(String, String)> = app_selectors
        .iter()
        .map(|s| (s.attribute.clone(), s.display_value()))
        .collect();
    assert_eq!(
        values,
        BTreeSet::from([
            ("data-testid".to_string(), "publish".to_string()),
            ("id".to_string(), "save".to_string()),
            ("id".to_string(), "user-${id}".to_string()),
        ])
    );
}

#[test]
fn extracts_app_selectors_with_regexes_directly() {
    let mut regexes_map = BTreeMap::new();
    regexes_map.insert("dataPw".to_string(), "data-pw".to_string());
    let regexes = compile_selector_regexes(&["data-testid".to_string()], &regexes_map);

    let app_selectors = extract_app_selectors_with_regexes(
        Path::new("app/component.tsx"),
        r#"
        export function Component({ id }) {
            return <>
                <button data-testid="submit-btn" />
                <CustomComponent dataPw="cancel-btn" />
                <button id="ignored-btn" />
                <div data-testid={`dynamic-${id}`} />
            </>;
        }
        "#,
        &regexes,
    )
    .unwrap();

    let values: BTreeSet<(String, String)> = app_selectors
        .iter()
        .map(|s| (s.attribute.clone(), s.display_value()))
        .collect();

    assert_eq!(
        values,
        BTreeSet::from([
            ("data-testid".to_string(), "submit-btn".to_string()),
            ("data-pw".to_string(), "cancel-btn".to_string()),
            ("data-testid".to_string(), "dynamic-${id}".to_string()),
        ])
    );
}

#[test]
fn exact_and_operator_matchers_cover_static_values() {
    let app = AppSelector {
        file: PathBuf::from("app/page.tsx"),
        attribute: "data-testid".to_string(),
        value: AppSelectorValue::Exact("save-button".to_string()),
        line: 1,
        recovered: false,
        origin: None,
        certainty: Default::default(),
    };
    let source = fixture_source(&["ast-snippets", "selectors", "exact-operator-matchers.ts"]);
    let selectors = crate::selectors::extract_playwright_selectors(
        &source,
        &["data-testid".to_string()],
        &["data-testid".to_string()],
    );
    assert!(selectors.iter().all(|s| app.matches_playwright(s)));

    assert!(!AppSelectorValue::Unsupported("x".to_string())
        .matches_selector(&SelectorMatcher::Exact("x".to_string())));

    let mut regexes = BTreeMap::new();
    regexes.insert("dataPw".to_string(), "data-pw".to_string());
    let selector_regexes = compile_selector_regexes(&["data-testid".to_string()], &regexes);
    assert!(selector_regexes
        .app_attributes
        .contains(&"data-testid".to_string()));
}
