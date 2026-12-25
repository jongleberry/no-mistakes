//! The inline project objects of a Jest config's `projects` array, so rules
//! can anchor each project's matchers the way Jest reads them.

use crate::codebase::ts_source::unwrap_ts_wrappers;
use crate::integration_tests::test_config::shared;
use oxc_ast::ast::{Expression, ObjectExpression, ObjectPropertyKind};
use std::collections::BTreeMap;

/// The object literals written inline in the exported config's `projects`
/// array, with `const` aliases resolved. Path entries and dynamic entries
/// carry no object in this file, so they are not here.
pub(crate) fn inline_project_objects<'a>(
    bindings: &BTreeMap<String, &'a Expression<'a>>,
    object: &'a ObjectExpression<'a>,
) -> Vec<&'a ObjectExpression<'a>> {
    let mut projects = Vec::new();
    for property in &object.properties {
        let ObjectPropertyKind::ObjectProperty(property) = property else {
            continue;
        };
        if shared::property_key_name(&property.key).as_deref() != Some("projects") {
            continue;
        }
        let value = shared::expression_value(&property.value, bindings);
        let Expression::ArrayExpression(array) = unwrap_ts_wrappers(value) else {
            continue;
        };
        for element in &array.elements {
            let Some(element) = element.as_expression() else {
                continue;
            };
            let expression = shared::expression_value(element, bindings);
            if let Expression::ObjectExpression(inline) = unwrap_ts_wrappers(expression) {
                projects.push(inline.as_ref());
            }
        }
    }
    projects
}
