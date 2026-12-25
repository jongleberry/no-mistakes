use super::string_attr;
use crate::analysis::app_text::{extract_app_text_targets, AppTextOptions};
use crate::selectors::scoped_defaults::ScopedDefaults;
use crate::selectors::FileValues;
use oxc_ast::ast::JSXOpeningElement;
use oxc_ast_visit::{walk, Visit};
use std::collections::BTreeMap;

#[test]
fn shadowed_prop_default_is_not_attached_to_app_text_target() {
    let path = crate::test_support::fixture_path(&[
        "ast-snippets",
        "selectors",
        "shadowed-prop-default.tsx",
    ]);
    let root = path.parent().unwrap();
    let source = std::fs::read_to_string(&path).expect("fixture should read");
    let attrs = vec!["data-testid".to_string()];
    let component_attrs = BTreeMap::new();
    let options = AppTextOptions {
        selector_attributes: &attrs,
        component_selector_attributes: &component_attrs,
        html_ids: false,
    };
    let targets = extract_app_text_targets(root, &path, &source, &options).expect("fixture parses");

    for shadowed_text in ["Shadowed item", "Destructured item", "FnExpr item"] {
        let matched: Vec<_> = targets
            .iter()
            .filter(|target| target.text == shadowed_text)
            .collect();
        assert!(!matched.is_empty(), "expected target for {shadowed_text}");
        assert!(
            !matched
                .iter()
                .flat_map(|target| &target.selector_refs)
                .any(|selector| selector.value == "shadowed-row"),
            "unexpected shadowed-row selector on {shadowed_text}: {matched:?}"
        );
    }

    let kept: Vec<_> = targets
        .iter()
        .filter(|target| target.text == "Kept item")
        .collect();
    assert!(!kept.is_empty(), "expected target for Kept item");
    assert!(kept.iter().any(|target| {
        target
            .selector_refs
            .iter()
            .any(|selector| selector.attribute == "data-testid" && selector.value == "kept-row")
    }));

    let direct_values = crate::ast::with_program(&path, &source, |program, source| {
        let values = FileValues::new(&path, program);
        let defaults = ScopedDefaults::collect(&values);
        struct AttrVisitor<'a, 's, 'p> {
            source: &'a str,
            defaults: &'s ScopedDefaults<'s, 'p>,
            found: Vec<Option<String>>,
        }
        impl<'a> Visit<'a> for AttrVisitor<'a, '_, '_> {
            fn visit_jsx_opening_element(&mut self, opening: &JSXOpeningElement<'a>) {
                if let Some(value) = string_attr(opening, "data-testid", self.source, self.defaults)
                {
                    self.found.push(Some(value));
                }
                walk::walk_jsx_opening_element(self, opening);
            }
        }
        let mut visitor = AttrVisitor {
            source,
            defaults: &defaults,
            found: Vec::new(),
        };
        visitor.visit_program(program);
        visitor.found
    })
    .expect("fixture parses");
    assert_eq!(direct_values, vec![Some("kept-row".to_string())]);
}
