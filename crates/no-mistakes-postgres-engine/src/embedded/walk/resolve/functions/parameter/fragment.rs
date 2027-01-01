use super::{
    byte_offset_to_line, chain, source_positions, unwrap_ts_wrappers, CallExpression, Expression,
    FormalParameters, HashSet, ParameterFragment, TagShadows,
};
mod origins;

pub(super) fn alias_or_append(
    expr: &Expression<'_>,
    aliases: &HashSet<&str>,
    params: &FormalParameters<'_>,
    shadows: &TagShadows,
    source: &str,
) -> Option<Option<ParameterFragment>> {
    match unwrap_ts_wrappers(expr) {
        Expression::Identifier(ident) if aliases.contains(ident.name.as_str()) => Some(None),
        Expression::CallExpression(call) => {
            append(call, aliases, params, shadows, source).map(Some)
        }
        _ => None,
    }
}

pub(super) fn append(
    call: &CallExpression<'_>,
    aliases: &HashSet<&str>,
    params: &FormalParameters<'_>,
    shadows: &TagShadows,
    source: &str,
) -> Option<ParameterFragment> {
    let arg = argument(call, aliases)?;
    let mut names = HashSet::new();
    for param in &params.items {
        super::super::super::for_each_bound_name(&param.pattern, &mut |name| {
            names.insert(name.to_string());
        });
    }
    if !static_append_fragment(arg, &names, aliases) {
        return None;
    }
    // The fragment shape check permits only direct scalar placeholders. It
    // rejects builder aliases and calls that could mutate the builder.
    let sql = chain::resolve_expr(
        arg,
        super::super::MAX_RESOLVE_DEPTH,
        &mut |_, _, _| None,
        &mut |tag| names.contains(tag) || aliases.contains(tag) || shadows.contains(tag),
        &mut |_| None,
        &mut |_| None,
        chain::ChainContext {
            source,
            imported_sql_tags: shadows.imported_tags(),
        },
    )?
    .sql;
    Some(render(arg, source, call.span.start, sql))
}

fn render(arg: &Expression<'_>, source: &str, site: u32, sql: String) -> ParameterFragment {
    let line = byte_offset_to_line(source, site as usize);
    let positions =
        source_positions::for_rendered_expression(arg, source, site as usize, line, Some(&sql));
    let origins = origins::collect(arg, source, &sql);
    ParameterFragment {
        append_site: site,
        sql,
        line,
        positions,
        origins,
    }
}

fn static_append_fragment(
    expr: &Expression<'_>,
    scalar_params: &HashSet<String>,
    aliases: &HashSet<&str>,
) -> bool {
    match unwrap_ts_wrappers(expr) {
        Expression::StringLiteral(_) => true,
        Expression::TemplateLiteral(template) => template.expressions.is_empty(),
        Expression::TaggedTemplateExpression(tagged) => {
            tagged
                .quasi
                .expressions
                .iter()
                .all(|value| match unwrap_ts_wrappers(value) {
                    Expression::Identifier(ident) => {
                        scalar_params.contains(ident.name.as_str())
                            && !aliases.contains(ident.name.as_str())
                    }
                    Expression::StringLiteral(_)
                    | Expression::NumericLiteral(_)
                    | Expression::BooleanLiteral(_)
                    | Expression::NullLiteral(_) => true,
                    _ => false,
                })
        }
        _ => false,
    }
}

pub(super) fn argument<'a, 'b>(
    call: &'a CallExpression<'b>,
    aliases: &HashSet<&str>,
) -> Option<&'a Expression<'b>> {
    if call.arguments.len() != 1 || call.optional {
        return None;
    }
    let Expression::StaticMemberExpression(member) = unwrap_ts_wrappers(&call.callee) else {
        return None;
    };
    if member.property.name != "append" || member.optional {
        return None;
    }
    let Expression::Identifier(receiver) = unwrap_ts_wrappers(&member.object) else {
        return None;
    };
    if !aliases.contains(receiver.name.as_str()) {
        return None;
    }
    call.arguments[0].as_expression()
}

pub(super) fn literal(
    arg: &Expression<'_>,
    visitor: &super::super::ScopeVisitor<'_>,
) -> Option<ParameterFragment> {
    let Expression::TaggedTemplateExpression(tag) = unwrap_ts_wrappers(arg) else {
        return None;
    };
    if !tag.quasi.expressions.is_empty() {
        return None;
    }
    let source = visitor.source;
    let sql = chain::resolve_expr(
        arg,
        super::super::MAX_RESOLVE_DEPTH,
        &mut |_, _, _| None,
        &mut |name| super::super::super::compose::tag_shadowed(name, visitor),
        &mut |_| None,
        &mut |_| None,
        chain::ChainContext {
            source,
            imported_sql_tags: visitor.functions.imported_sql_tags(),
        },
    )?
    .sql;
    Some(render(arg, source, tag.span.start, sql))
}
