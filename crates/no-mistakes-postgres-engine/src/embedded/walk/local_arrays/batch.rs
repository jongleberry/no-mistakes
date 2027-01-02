//! An unknown number of bind tuples need not hide a query's first statement.
//! Keep this as start evidence only. The joined text is not a complete variant.
use super::{
    handle_syntax::{frame, is_const},
    lists,
    numbers::declaration,
};
use no_mistakes_ts_facts::{ast::template_quasi_text, syntax_helpers::unwrap_ts_wrappers};
use oxc_ast::ast::{BinaryOperator, BindingPattern, Expression, TemplateLiteral};
use oxc_ast::AstKind;
use oxc_semantic::Semantic;
use sqlparser::{
    dialect::PostgreSqlDialect,
    tokenizer::{Token, Tokenizer},
};

/// The first interpolation is a constant template containing one joined list.
/// The other interpolations, if any, print only parameter numbers.
pub(super) fn single_cte(semantic: &Semantic<'_>, outer: &TemplateLiteral<'_>) -> Option<()> {
    let (head, rest) = outer.expressions.split_first()?;
    let Expression::TemplateLiteral(inner) = initializer(semantic, head)? else {
        return None;
    };
    let [join] = inner.expressions.as_slice() else {
        return None;
    };
    if !clean(inner) || !clean(outer) || !rest.iter().all(|hole| number(semantic, hole, 8)) {
        return None;
    }
    let mut sql = template_quasi_text(&outer.quasis[0]).into_owned();
    sql.push_str(&template_quasi_text(&inner.quasis[0]));
    // Require a complete leading keyword before the join, outside any comment.
    let tokens = Tokenizer::new(&PostgreSqlDialect {}, &sql)
        .tokenize()
        .ok()?;
    let mut words = tokens
        .iter()
        .filter(|token| !matches!(token, Token::Whitespace(_)));
    let first = words.next()?;
    if !matches!(first, Token::Word(word) if word.keyword == sqlparser::keywords::Keyword::WITH)
        || words.next().is_none()
        || !joined_rows(semantic, join)?
    {
        return None;
    }
    Some(())
}

fn clean(template: &TemplateLiteral<'_>) -> bool {
    template
        .quasis
        .iter()
        .all(|q| !template_quasi_text(q).contains(';'))
}

fn initializer<'a>(
    semantic: &'a Semantic<'a>,
    expr: &Expression<'_>,
) -> Option<&'a Expression<'a>> {
    let Expression::Identifier(id) = unwrap_ts_wrappers(expr) else {
        return None;
    };
    let node = declaration(semantic, id)?;
    let AstKind::VariableDeclarator(d) = semantic.nodes().kind(node) else {
        return None;
    };
    if !is_const(semantic, node) || !matches!(d.id, BindingPattern::BindingIdentifier(_)) {
        return None;
    }
    d.init.as_ref().map(unwrap_ts_wrappers)
}

/// A local empty array observed only through direct pushes and literal joins.
/// Even a loop or a skipped push cannot introduce another statement.
fn joined_rows(semantic: &Semantic<'_>, expr: &Expression<'_>) -> Option<bool> {
    let Expression::CallExpression(join) = unwrap_ts_wrappers(expr) else {
        return None;
    };
    let Expression::StaticMemberExpression(member) = unwrap_ts_wrappers(&join.callee) else {
        return None;
    };
    let Expression::Identifier(list) = unwrap_ts_wrappers(&member.object) else {
        return None;
    };
    if member.property.name != "join"
        || !matches!(initializer(semantic, &member.object)?, Expression::ArrayExpression(a) if a.elements.is_empty())
    {
        return None;
    }
    let symbol = semantic
        .scoping()
        .get_reference(list.reference_id.get()?)
        .symbol_id()?;
    // A module-level export can be mutated in a different file.
    let home = frame(semantic, semantic.scoping().symbol_declaration(symbol));
    if !matches!(
        semantic.nodes().kind(home),
        AstKind::Function(_) | AstKind::ArrowFunctionExpression(_)
    ) {
        return None;
    }
    let mut pushed = false;
    for reference in semantic.scoping().get_resolved_references(symbol) {
        let (_, method, call) = lists::method_call(semantic, reference.node_id())?;
        match method.as_str() {
            "join" if !lists::literal_separator(call)?.contains(';') => {}
            "push" => {
                for arg in &call.arguments {
                    let Expression::TemplateLiteral(row) = unwrap_ts_wrappers(arg.as_expression()?)
                    else {
                        return None;
                    };
                    if !clean(row) || !row.expressions.iter().all(|hole| number(semantic, hole, 8))
                    {
                        return None;
                    }
                    pushed = true;
                }
            }
            _ => return None,
        }
    }
    Some(pushed)
}

/// Array length is numeric even when its contents change. An annotation or
/// a replaceable push method alone is not sufficient here.
fn number(semantic: &Semantic<'_>, expr: &Expression<'_>, depth: u8) -> bool {
    let Some(depth) = depth.checked_sub(1) else {
        return false;
    };
    match unwrap_ts_wrappers(expr) {
        Expression::NumericLiteral(_) => true,
        Expression::StaticMemberExpression(m) => {
            !m.optional
                && m.property.name == "length"
                && matches!(
                    initializer(semantic, &m.object),
                    Some(Expression::ArrayExpression(_))
                )
        }
        Expression::Identifier(_) => {
            initializer(semantic, expr).is_some_and(|init| number(semantic, init, depth))
        }
        Expression::BinaryExpression(b) => {
            matches!(
                b.operator,
                BinaryOperator::Addition | BinaryOperator::Subtraction
            ) && number(semantic, &b.left, depth)
                && number(semantic, &b.right, depth)
        }
        _ => false,
    }
}
