use crate::embedded::tags;
use crate::fx::FxHashMap;
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{
    BindingPattern, Expression, Function, TaggedTemplateExpression, VariableDeclaration,
    VariableDeclarationKind,
};
use oxc_span::GetSpan;

pub(super) fn static_tagged_sql(
    tagged: &TaggedTemplateExpression<'_>,
    options: &crate::EmbeddedSqlOptions,
) -> Option<String> {
    if !tagged.quasi.expressions.is_empty() {
        return None;
    }
    let raw = tags::is_string_raw_tag_spelling(&tagged.tag);
    if !raw && options.trusted_sql_tags.is_empty() {
        return None;
    }
    tagged
        .quasi
        .quasis
        .first()
        .map(|quasi| tags::quasi_text(quasi, raw).into_owned())
}

pub(super) fn static_sql_literal(
    expr: &Expression<'_>,
    options: &crate::EmbeddedSqlOptions,
    functions: &super::super::resolve::LocalFunctions,
) -> Option<String> {
    let expr = unwrap_ts_wrappers(expr);
    match expr {
        Expression::StringLiteral(_) => crate::embedded::sql_text(expr),
        Expression::TemplateLiteral(template) if template.expressions.is_empty() => {
            crate::embedded::sql_text(expr)
        }
        Expression::TaggedTemplateExpression(tagged) => {
            let tags_set = functions.imported_sql_tags();
            let raw_ok = tags::is_string_raw_tag_spelling(&tagged.tag)
                && tagged.quasi.expressions.is_empty();
            let trusted_ok = !options.trusted_sql_tags.is_empty()
                && !tags::interpolating_untrusted_tag(
                    expr,
                    &mut |name| functions.is_tag_shadowed(name),
                    tags_set,
                );
            if !raw_ok && !trusted_ok {
                return None;
            }
            let mut sql = String::new();
            for (index, quasi) in tagged.quasi.quasis.iter().enumerate() {
                if index > 0 {
                    sql.push_str(&format!("${index}"));
                }
                sql.push_str(&tags::quasi_text(
                    quasi,
                    tags::is_string_raw_tag_spelling(&tagged.tag),
                ));
            }
            Some(sql)
        }
        _ => None,
    }
}

pub(super) fn collect_const_sql(
    decl: &VariableDeclaration<'_>,
    options: &crate::EmbeddedSqlOptions,
    functions: &super::super::resolve::LocalFunctions,
    out: &mut FxHashMap<String, String>,
) {
    if decl.kind != VariableDeclarationKind::Const {
        return;
    }
    for declarator in &decl.declarations {
        if let BindingPattern::BindingIdentifier(id) = &declarator.id {
            if let Some(sql) = declarator
                .init
                .as_ref()
                .and_then(|init| static_sql_literal(init, options, functions))
            {
                out.insert(id.name.to_string(), sql);
            }
        }
    }
}

pub(super) fn resolve_sql_arg(
    walker: &super::body::BodyWalker<'_, '_>,
    arg: &Expression<'_>,
) -> Option<String> {
    let arg = unwrap_ts_wrappers(arg);
    static_sql_literal(arg, walker.ctx.options, walker.ctx.functions).or_else(|| {
        let Expression::Identifier(id) = arg else {
            return None;
        };
        walker.lookup_sql(id.name.as_str())
    })
}

pub(super) fn decl_start(func: &Function<'_>) -> u32 {
    func.id
        .as_ref()
        .map_or(func.span.start, |id| id.span().start)
}
