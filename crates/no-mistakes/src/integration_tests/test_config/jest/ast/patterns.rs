use super::{shared, unwrap_ts_wrappers, JestRawOptions};
use crate::codebase::ts_source::line_number;
use crate::integration_tests::runner_config::record_unresolved_jest_config;
use oxc_ast::ast::{ArrayExpressionElement, Expression};
use oxc_span::GetSpan;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

pub(super) fn apply(
    key: &str,
    value: &Expression<'_>,
    bindings: &BTreeMap<String, &Expression<'_>>,
    source: &str,
    path: &Path,
    options: &mut JestRawOptions,
) {
    let mut pending = vec![(value, key != "testRegex")];
    let mut arrays = BTreeSet::new();
    let mut values = Vec::new();
    let mut has_dynamic = false;
    while let Some((expr, require_array)) = pending.pop() {
        let resolved = unwrap_ts_wrappers(shared::expression_value(expr, bindings));
        let line = line_number(source, expr.span().start) as u32;
        if let Expression::ArrayExpression(array) = resolved {
            if !arrays.insert(array.span.start) {
                continue;
            }
            for item in array.elements.iter().rev() {
                if let ArrayExpressionElement::SpreadElement(spread) = item {
                    pending.push((&spread.argument, true));
                } else if let Some(item) = item.as_expression() {
                    pending.push((item, false));
                } else {
                    has_dynamic = true;
                    record_unresolved_jest_config(path, line);
                }
            }
            continue;
        }
        let text = if require_array {
            None
        } else if key == "testRegex" {
            super::super::ast_extract::extract_regex_pattern(resolved, source)
        } else {
            shared::optional_string(resolved, source)
        };
        if let Some(text) = text {
            values.push(text);
        } else {
            has_dynamic = true;
            record_unresolved_jest_config(path, line);
        }
    }
    match key {
        "testMatch" => {
            options.test_match = Some(values);
            options.test_match_has_dynamic = has_dynamic;
        }
        "testRegex" => options.test_regex = Some(values),
        _ => options.test_path_ignore_patterns = Some(values),
    }
}
