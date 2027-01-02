//! Anonymous `export default` string constants.
//!
//! The dependency extractor records a bare `export default QUERY` under
//! `QUERY`, and every other expression default under `default`. A namespace
//! member (`ns.CONST`) is not a hole this walk can fill.

use super::super::super::super::super::tags::quasi_text;
use super::{Initializers, ScopeVisitor};
use crate::embedded::helpers::{sentinel, ExportedConstant};
use crate::embedded::walk::resolve::functions::provenance::RecoveredSql;
use oxc_ast::ast::{ExportDefaultDeclaration, ExportDefaultDeclarationKind, Expression};
use oxc_span::GetSpan;

/// Local name `record_local_export_binding` uses for an expression default.
const DEFAULT_LOCAL: &str = "default";

pub(super) fn record<'p, 'a: 'p>(
    visitor: &mut ScopeVisitor<'_>,
    export: &ExportDefaultDeclaration<'_>,
    initializers: impl FnOnce() -> &'p Initializers<'p, 'a>,
) {
    if let ExportDefaultDeclarationKind::Identifier(ident) = &export.declaration {
        super::record_export(
            visitor,
            Some(ident.name.as_str()),
            initializers().get(ident.name.as_str()).copied(),
        );
        return;
    }
    let Some(expression) = export.declaration.as_expression() else {
        return;
    };
    // Parentheses and type assertions are not bare identifiers, so locate
    // still calls the binding `default`.
    let expression = expression.get_inner_expression();
    let constant = if let Expression::Identifier(ident) = expression {
        super::exported_constant(
            visitor,
            ident.name.as_str(),
            initializers().get(ident.name.as_str()).copied(),
        )
    } else {
        literal_constant(visitor, expression)
    };
    let Some(constant) = constant.or_else(|| fragment_default(visitor, expression)) else {
        return;
    };
    visitor
        .exported_constants
        .insert(DEFAULT_LOCAL.to_string(), constant);
}

/// Records an expression default that is, holds, or may be a fragment.
/// Direct `root.member` reads carry `member_read` so cross-file lookup can
/// still clear the guard when the target export is a known scalar; all other
/// matches stay conservatively marked as fragments.
fn fragment_default(
    visitor: &ScopeVisitor<'_>,
    expression: &Expression<'_>,
) -> Option<ExportedConstant> {
    super::fragment_scan::may_be_fragment(visitor, expression).then(|| ExportedConstant {
        numeric: false,
        member_read: match expression {
            Expression::StaticMemberExpression(member) => {
                match member.object.get_inner_expression() {
                    Expression::Identifier(root) => Some(Box::new((
                        root.name.to_string(),
                        member.property.name.to_string(),
                    ))),
                    _ => None,
                }
            }
            _ => None,
        },
        fragment: true,
        sql: RecoveredSql {
            invocations: Default::default(),
            origins: Vec::new(),
            sql: String::new(),
            line: no_mistakes_ts_facts::syntax_helpers::byte_offset_to_line(
                visitor.source,
                expression.span().start as usize,
            ),
            positions: Vec::new(),
        },
    })
}

fn literal_constant(
    visitor: &ScopeVisitor<'_>,
    expression: &Expression<'_>,
) -> Option<ExportedConstant> {
    Some(ExportedConstant {
        numeric: false,
        member_read: None,
        // Template interpolation rejects fragment constants. A string default
        // has to stay a string so `${query}` can splice it.
        fragment: false,
        sql: RecoveredSql::literal(expression, visitor.source, literal_sql(expression)?),
    })
}

fn literal_sql(expression: &Expression<'_>) -> Option<String> {
    let sql = match expression {
        Expression::StringLiteral(literal) => {
            no_mistakes_ts_facts::ast::js_literal(literal).into_owned()
        }
        Expression::TemplateLiteral(template) if template.expressions.is_empty() => template
            .quasis
            .iter()
            .map(|quasi| quasi_text(quasi, false))
            .collect(),
        _ => return None,
    };
    (!sql.contains('\0') && !sentinel::contains(&sql)).then_some(sql)
}
