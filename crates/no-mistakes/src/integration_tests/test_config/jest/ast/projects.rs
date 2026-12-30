use super::{
    line_number, parse_object_options, shared, unwrap_ts_wrappers, BTreeMap, BTreeSet, Expression,
    GetSpan, JestProjectEntry, Result, Scope,
};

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
