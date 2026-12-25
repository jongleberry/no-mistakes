use super::ScopedDefaults;
use crate::selectors::values::FileValues;
use crate::selectors::{
    compile_selector_regexes, extract_app_selectors,
    extract_app_selectors_from_program_from_visible_deferred,
};
use crate::test_support::fixture_path;
use no_mistakes_ts_analysis::playwright_selectors::Certainty;
use no_mistakes_ts_facts::fx::PathSet;
use no_mistakes_ts_facts::path_norm::normalize_path;
use oxc_ast::ast::{JSXAttributeItem, JSXExpression, JSXOpeningElement};
use oxc_ast_visit::{walk, Visit};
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

    let direct = crate::ast::with_program(&path, &source, |program, _| {
        let values = FileValues::new(&path, program);
        let defaults = ScopedDefaults::collect(&values);
        struct IdVisitor<'s, 'p> {
            defaults: &'s ScopedDefaults<'s, 'p>,
            resolved: Vec<Option<String>>,
        }
        impl<'a> Visit<'a> for IdVisitor<'_, '_> {
            fn visit_jsx_opening_element(&mut self, opening: &JSXOpeningElement<'a>) {
                for item in &opening.attributes {
                    let JSXAttributeItem::Attribute(attr) = item else {
                        continue;
                    };
                    if !matches!(
                        &attr.name,
                        oxc_ast::ast::JSXAttributeName::Identifier(n) if n.name == "data-testid"
                    ) {
                        continue;
                    }
                    if let Some(oxc_ast::ast::JSXAttributeValue::ExpressionContainer(c)) =
                        &attr.value
                    {
                        if let JSXExpression::Identifier(id) = &c.expression {
                            self.resolved.push(self.defaults.resolve(id));
                        }
                    }
                }
                walk::walk_jsx_opening_element(self, opening);
            }
        }
        let mut visitor = IdVisitor {
            defaults: &defaults,
            resolved: Vec::new(),
        };
        visitor.visit_program(program);
        visitor.resolved
    })
    .unwrap();
    assert_eq!(direct, vec![None, None, None, Some("kept-row".to_string())]);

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

#[test]
fn prop_default_is_kept_before_a_later_write_and_dropped_after_it() {
    let path = normalize_path(&fixture_path(&[
        "ast-snippets",
        "selectors",
        "prop-default-written-after-read.tsx",
    ]));
    let source = std::fs::read_to_string(&path).unwrap();
    let attrs = vec!["data-testid".to_string()];

    let direct = crate::ast::with_program(&path, &source, |program, _| {
        let values = FileValues::new(&path, program);
        let defaults = ScopedDefaults::collect(&values);
        struct IdVisitor<'s, 'p> {
            defaults: &'s ScopedDefaults<'s, 'p>,
            resolved: Vec<Option<String>>,
        }
        impl<'a> Visit<'a> for IdVisitor<'_, '_> {
            fn visit_jsx_opening_element(&mut self, opening: &JSXOpeningElement<'a>) {
                for item in &opening.attributes {
                    let JSXAttributeItem::Attribute(attr) = item else {
                        continue;
                    };
                    if !matches!(
                        &attr.name,
                        oxc_ast::ast::JSXAttributeName::Identifier(n) if n.name == "data-testid"
                    ) {
                        continue;
                    }
                    if let Some(oxc_ast::ast::JSXAttributeValue::ExpressionContainer(c)) =
                        &attr.value
                    {
                        if let JSXExpression::Identifier(id) = &c.expression {
                            self.resolved.push(self.defaults.resolve(id));
                        }
                    }
                }
                walk::walk_jsx_opening_element(self, opening);
            }
        }
        let mut visitor = IdVisitor {
            defaults: &defaults,
            resolved: Vec::new(),
        };
        visitor.visit_program(program);
        visitor.resolved
    })
    .unwrap();
    assert_eq!(direct, vec![Some("row".to_string()), None]);

    let max_selectors = extract_app_selectors(&path, &source, &attrs, &BTreeMap::new()).unwrap();
    let max_values: Vec<_> = max_selectors
        .iter()
        .map(|s| (s.line, s.display_value(), s.recovered, s.certainty))
        .collect();
    assert_eq!(
        max_values,
        vec![
            (2, "row".to_string(), false, Certainty::Sure),
            (4, "row-compact".to_string(), true, Certainty::Sure),
        ]
    );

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
    assert_eq!(low_selectors.len(), 2);
    assert_eq!(low_selectors[0].line, 2);
    assert_eq!(low_selectors[0].display_value(), "row");
    assert!(low_selectors[0].is_literal_exact());
    assert_eq!(low_selectors[1].line, 4);
    assert_eq!(low_selectors[1].display_value(), "{id}");
    assert!(low_selectors[1].unsupported_dynamic());
}
