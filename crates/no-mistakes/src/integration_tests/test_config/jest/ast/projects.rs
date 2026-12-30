use super::spreads::Scope;
use super::{
    assign, factory_call, parse_object_options, shared, unwrap_ts_wrappers, JestProjectEntry,
    JestRawOptions,
};
use crate::codebase::ts_source::line_number;
use anyhow::Result;
use oxc_ast::ast::Expression;
use oxc_span::GetSpan;
use std::collections::{BTreeMap, BTreeSet};

pub(super) fn extract_projects(
    value: &Expression<'_>,
    bindings: &BTreeMap<String, &Expression<'_>>,
    source: &str,
    scope: &Scope<'_>,
) -> Result<Vec<JestProjectEntry>> {
    let line = line_number(source, value.span().start) as u32;
    let Expression::ArrayExpression(array) = value else {
        return Ok(vec![JestProjectEntry::Dynamic { line }]);
    };
    let mut entries = Vec::new();
    for element in &array.elements {
        let Some(expr) = element.as_expression() else {
            entries.push(JestProjectEntry::Dynamic { line });
            continue;
        };
        let resolved = unwrap_ts_wrappers(shared::expression_value(expr, bindings));
        if let Some(path_str) = shared::optional_string(resolved, source) {
            entries.push(JestProjectEntry::Path(path_str));
            continue;
        }
        if let Some(call) = assign::as_object_assign(resolved) {
            let mut child = JestRawOptions::default();
            assign::apply_object_assign(
                call,
                bindings,
                source,
                scope,
                &mut BTreeSet::new(),
                &mut child,
            )?;
            entries.push(JestProjectEntry::Inline(Box::new(child)));
            continue;
        }
        let mut factory_child = JestRawOptions::default();
        if factory_call::try_apply_factory_call(
            resolved,
            bindings,
            source,
            scope,
            &mut factory_child,
        )? {
            entries.push(JestProjectEntry::Inline(Box::new(factory_child)));
            continue;
        }
        let mut seen = BTreeSet::new();
        if let Some(object) = shared::expression_config_object(resolved, bindings, &mut seen) {
            let child = parse_object_options(object, bindings, source, scope)?;
            entries.push(JestProjectEntry::Inline(Box::new(child)));
        } else {
            let item_line = line_number(source, expr.span().start) as u32;
            entries.push(JestProjectEntry::Dynamic { line: item_line });
        }
    }
    Ok(entries)
}
