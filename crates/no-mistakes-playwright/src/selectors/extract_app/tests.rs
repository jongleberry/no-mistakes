use crate::selectors::{
    extract_app_selectors, extract_app_selectors_from_program_from_visible_deferred,
};
use std::collections::BTreeMap;
use std::path::Path;

#[test]
fn test_extract_app_selectors_basic() {
    let path = Path::new("test.tsx");
    let source = r#"
        export function Page() {
            return (
                <>
                    <button data-testid="save-btn" />
                    <CustomButton customTestId="custom-btn" />
                    <div ignored-attr="ignored" />
                </>
            );
        }
    "#;

    let attributes = vec!["data-testid".to_string()];
    let mut component_attributes = BTreeMap::new();
    component_attributes.insert("customTestId".to_string(), "data-testid".to_string());

    let selectors =
        extract_app_selectors(path, source, &attributes, &component_attributes).unwrap();

    let mut values: Vec<_> = selectors
        .iter()
        .map(|s| (s.attribute.clone(), s.display_value()))
        .collect();
    values.sort();

    assert_eq!(
        values,
        vec![
            ("data-testid".to_string(), "custom-btn".to_string()),
            ("data-testid".to_string(), "save-btn".to_string()),
        ]
    );
}

#[test]
fn test_extract_app_selectors_empty() {
    let path = Path::new("test.tsx");
    let source = "export const x = 1;";

    let attributes = vec!["data-testid".to_string()];
    let component_attributes = BTreeMap::new();

    let selectors =
        extract_app_selectors(path, source, &attributes, &component_attributes).unwrap();
    assert!(selectors.is_empty());
}

#[test]
fn skip_dynamic_recovery_keeps_literals_and_prop_defaults_only() {
    let path = Path::new("page.tsx");
    let source = r#"
        export function Link({ 'data-pw': dataPw = 'rss-feed-link' }) {
            return <a data-pw={dataPw}>RSS</a>;
        }
        export function Page() {
            const ID = 'from-const';
            return (
                <>
                    <button data-testid="save" />
                    <button data-testid={"publish"} />
                    <button data-testid={ID} />
                    <button data-testid={true ? 'a' : 'b'} />
                </>
            );
        }
    "#;
    let regexes = crate::selectors::compile_selector_regexes(
        &["data-testid".to_string(), "data-pw".to_string()],
        &BTreeMap::new(),
    );
    let visible: no_mistakes_ts_facts::fx::PathSet = [path.to_path_buf()].into_iter().collect();
    let skipped = crate::ast::with_program(path, source, |program, source| {
        extract_app_selectors_from_program_from_visible_deferred(
            path,
            source,
            &crate::selectors::FileValues::new(path, program),
            &regexes,
            &visible,
            false,
        )
    })
    .unwrap();
    let recovered = crate::ast::with_program(path, source, |program, source| {
        extract_app_selectors_from_program_from_visible_deferred(
            path,
            source,
            &crate::selectors::FileValues::new(path, program),
            &regexes,
            &visible,
            true,
        )
    })
    .unwrap();

    let skipped_values: Vec<_> = skipped
        .iter()
        .map(|selector| {
            (
                selector.display_value(),
                selector.is_literal_exact(),
                selector.unsupported_dynamic(),
            )
        })
        .collect();
    assert!(skipped_values.contains(&("save".to_string(), true, false)));
    assert!(skipped_values.contains(&("publish".to_string(), true, false)));
    assert!(skipped_values.contains(&("rss-feed-link".to_string(), true, false)));
    assert!(skipped
        .iter()
        .any(|selector| { selector.display_value() == "{ID}" && selector.unsupported_dynamic() }));
    assert!(skipped.iter().any(|selector| {
        selector.unsupported_dynamic() && selector.display_value().contains('?')
    }));
    assert!(recovered
        .iter()
        .any(|selector| { selector.display_value() == "from-const" && selector.recovered }));
}
