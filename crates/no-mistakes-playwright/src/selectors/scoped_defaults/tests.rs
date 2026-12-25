use crate::selectors::values::FileValues;
use crate::selectors::{
    compile_selector_regexes, extract_app_selectors,
    extract_app_selectors_from_program_from_visible_deferred,
};
use crate::test_support::fixture_path;
use no_mistakes_ts_analysis::playwright_selectors::Certainty;
use no_mistakes_ts_facts::fx::PathSet;
use no_mistakes_ts_facts::path_norm::normalize_path;
use std::collections::BTreeMap;

#[test]
fn shadowed_prop_default_is_ignored_while_unshadowed_twin_is_kept() {
    let path = normalize_path(&fixture_path(&[
        "ast-snippets",
        "selectors",
        "shadowed-prop-default.tsx",
    ]));
    let source = std::fs::read_to_string(&path).unwrap();
    let attrs = vec!["data-testid".to_string()];

    let max_selectors = extract_app_selectors(&path, &source, &attrs, &BTreeMap::new()).unwrap();
    let mut max_values: Vec<_> = max_selectors
        .iter()
        .map(|s| (s.display_value(), s.recovered, s.certainty))
        .collect();
    max_values.sort();
    assert_eq!(
        max_values,
        vec![
            ("kept-row".to_string(), false, Certainty::Sure),
            ("{id}".to_string(), false, Certainty::Sure),
            ("{id}".to_string(), false, Certainty::Sure),
            ("{id}".to_string(), false, Certainty::Sure),
        ]
    );
    assert!(!max_selectors
        .iter()
        .any(|s| s.display_value() == "shadowed-row"));

    let regexes = compile_selector_regexes(&attrs, &BTreeMap::new());
    let visible: PathSet = [path.clone()].into_iter().collect();
    let low_selectors = crate::ast::with_program(&path, &source, |program, source| {
        extract_app_selectors_from_program_from_visible_deferred(
            &path,
            source,
            &FileValues::new(&path, program),
            &regexes,
            &visible,
            false,
        )
    })
    .unwrap();
    let kept = low_selectors
        .iter()
        .filter(|s| s.display_value() == "kept-row")
        .collect::<Vec<_>>();
    assert_eq!(kept.len(), 1);
    assert!(kept[0].is_literal_exact());
    assert!(!kept[0].recovered);
    assert_eq!(kept[0].certainty, Certainty::Sure);
    assert!(!low_selectors
        .iter()
        .any(|s| s.display_value() == "shadowed-row"));
    assert_eq!(
        low_selectors
            .iter()
            .filter(|s| s.display_value() == "{id}" && s.unsupported_dynamic())
            .count(),
        3
    );
}
