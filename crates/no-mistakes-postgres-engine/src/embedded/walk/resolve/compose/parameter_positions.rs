use super::{
    count_placeholders, renumber_placeholders, static_fragment, unwrap_ts_wrappers, BinaryOperator,
    Expression, ScopeVisitor,
};

pub(in crate::embedded::walk) fn contains_parameter_helper(
    expr: &Expression<'_>,
    visitor: &ScopeVisitor<'_>,
) -> bool {
    let Expression::CallExpression(call) = unwrap_ts_wrappers(expr) else {
        return false;
    };
    match unwrap_ts_wrappers(&call.callee) {
        Expression::Identifier(ident) => {
            !visitor.shadowed_locally(ident.name.as_str())
                && (visitor.functions.is_parameter_builder(ident.name.as_str())
                    || visitor.is_hole_helper(ident.name.as_str())
                        && crate::embedded::walk::imported::passes_builder(visitor, call))
        }
        Expression::StaticMemberExpression(member) if member.property.name == "append" => {
            contains_parameter_helper(&member.object, visitor)
        }
        _ => false,
    }
}

pub(in crate::embedded::walk::resolve) fn parameter_source_positions(
    expr: &Expression<'_>,
    visitor: &ScopeVisitor<'_>,
) -> Option<Vec<crate::embedded::EmbeddedSqlSourcePosition>> {
    fn resolve(
        expr: &Expression<'_>,
        visitor: &ScopeVisitor<'_>,
    ) -> Option<(String, Vec<crate::embedded::EmbeddedSqlSourcePosition>, u32)> {
        let Expression::CallExpression(call) = unwrap_ts_wrappers(expr) else {
            return None;
        };
        match unwrap_ts_wrappers(&call.callee) {
            Expression::Identifier(ident) if !visitor.shadowed_locally(ident.name.as_str()) => {
                visitor
                    .functions
                    .call_positions(call, ident.name.as_str(), visitor)
            }
            Expression::StaticMemberExpression(member) if member.property.name == "append" => {
                let (base, mut positions, origin) = resolve(&member.object, visitor)?;
                let fragment = call.arguments.first()?.as_expression()?;
                let text = static_fragment(fragment, visitor)?;
                let (line, fragment_positions) = super::super::append::positions::fragment(
                    call,
                    visitor,
                    count_placeholders(&base),
                    &text,
                );
                super::super::append::positions::append(
                    &mut positions,
                    &base,
                    origin,
                    line,
                    &fragment_positions,
                );
                let text = renumber_placeholders(&text, count_placeholders(&base));
                Some((format!("{base}{text}"), positions, origin))
            }
            _ => None,
        }
    }
    resolve(expr, visitor).map(|(_, positions, _)| positions)
}

/// `head + tail` names consts. Their positions live on the bindings; the `+`
/// expression itself has no template span to measure.
pub(in crate::embedded::walk::resolve) fn binding_source_positions(
    expr: &Expression<'_>,
    visitor: &ScopeVisitor<'_>,
    sql: &str,
) -> Option<Vec<crate::embedded::EmbeddedSqlSourcePosition>> {
    if !mentions_binding(expr) {
        return None;
    }
    recovered_positions(expr, visitor, sql)
}

/// `sql`...`.append(...)` recovers text through the chain, which drops positions.
/// Attach those positions to the call when the expression itself recorded none.
pub(in crate::embedded::walk::resolve) fn append_chain_source_positions(
    expr: &Expression<'_>,
    visitor: &ScopeVisitor<'_>,
    sql: &str,
) -> Option<Vec<crate::embedded::EmbeddedSqlSourcePosition>> {
    if !is_append_chain(expr) {
        return None;
    }
    recovered_positions(expr, visitor, sql)
        .or_else(|| anchor_positions(super::resolve_dynamic_chain_prefix(expr, visitor)?, sql))
}

fn recovered_positions(
    expr: &Expression<'_>,
    visitor: &ScopeVisitor<'_>,
    sql: &str,
) -> Option<Vec<crate::embedded::EmbeddedSqlSourcePosition>> {
    anchor_positions(super::resolve_chain_recovered(expr, visitor)?, sql)
}

fn anchor_positions(
    recovered: super::functions::provenance::RecoveredSql,
    sql: &str,
) -> Option<Vec<crate::embedded::EmbeddedSqlSourcePosition>> {
    if recovered.sql != sql {
        return None;
    }
    let mut positions = recovered.positions;
    // A fragment with no recorded position is still anchored at its declaration.
    let anchored = positions
        .first()
        .is_some_and(|position| position.sql_line == 1 && position.sql_column == 1);
    if !anchored {
        positions.insert(
            0,
            crate::embedded::EmbeddedSqlSourcePosition {
                sql_line: 1,
                sql_column: 1,
                source_line: recovered.line,
                source_path: None,
                inserted: false,
            },
        );
    }
    Some(positions)
}

fn is_append_chain(expr: &Expression<'_>) -> bool {
    let Expression::CallExpression(call) = unwrap_ts_wrappers(expr) else {
        return false;
    };
    let Expression::StaticMemberExpression(member) = unwrap_ts_wrappers(&call.callee) else {
        return false;
    };
    member.property.name == "append"
}

fn mentions_binding(expr: &Expression<'_>) -> bool {
    match unwrap_ts_wrappers(expr) {
        Expression::Identifier(_) => true,
        Expression::BinaryExpression(binary) if binary.operator == BinaryOperator::Addition => {
            mentions_binding(&binary.left) || mentions_binding(&binary.right)
        }
        _ => false,
    }
}

pub(in crate::embedded::walk) fn non_helper_source_positions(
    expr: &Expression<'_>,
    visitor: &ScopeVisitor<'_>,
    start: usize,
    line: u32,
    sql: Option<&str>,
) -> Vec<crate::embedded::EmbeddedSqlSourcePosition> {
    if let Some(positions) = parameter_source_positions(expr, visitor) {
        return positions;
    }
    let mapped = {
        let expansions = visitor.literal_objects.expansions.borrow();
        crate::embedded::source_positions::try_for_spliced_expression(
            expr,
            visitor.source,
            start,
            line,
            sql,
            &expansions,
        )
    };
    if let Some(positions) = mapped {
        return positions;
    }
    let Some(text) = sql else {
        return Vec::new();
    };
    if let Some(positions) = binding_source_positions(expr, visitor, text)
        .or_else(|| append_chain_source_positions(expr, visitor, text))
    {
        return positions;
    }
    let mut positions = Vec::new();
    crate::embedded::source_positions::pin_unmapped(&mut positions, text, line);
    positions
}

pub(in crate::embedded::walk) fn expression_source_positions(
    expr: &Expression<'_>,
    visitor: &ScopeVisitor<'_>,
    start: usize,
    line: u32,
    sql: Option<&str>,
) -> Vec<crate::embedded::EmbeddedSqlSourcePosition> {
    super::helper_provenance(expr, visitor)
        .filter(|provenance| sql == Some(provenance.sql.as_str()))
        .map(|provenance| provenance.positions)
        .unwrap_or_else(|| non_helper_source_positions(expr, visitor, start, line, sql))
}
