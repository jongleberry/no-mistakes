//! Rows pushed in a loop have unknown cardinality. Keep one row shape only
//! when every push has that shape and no other reference can mutate the list.
mod insert;
use super::handle_syntax::{frame, is_const};
use super::{lists, numbers, FxHashMap};
use crate::embedded::tags::quasi_text;
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{BinaryOperator, BindingPattern};
use oxc_ast::ast::{BindingIdentifier, Expression, VariableDeclarator};
use oxc_ast::AstKind;
use oxc_semantic::{NodeId, Semantic};
use oxc_span::Span;
use sqlparser::dialect::PostgreSqlDialect;
use sqlparser::tokenizer::{Token, Tokenizer, Whitespace};

pub(super) fn record(
    semantic: &Semantic<'_>,
    node: NodeId,
    declaration: &VariableDeclarator<'_>,
    name: &BindingIdentifier<'_>,
    joins: &mut FxHashMap<Span, String>,
) -> Option<()> {
    let Expression::ArrayExpression(array) = unwrap_ts_wrappers(declaration.init.as_ref()?) else {
        return None;
    };
    let home = frame(semantic, node);
    if !array.elements.is_empty()
        || !is_const(semantic, node)
        || !matches!(
            semantic.nodes().kind(home),
            AstKind::Function(_) | AstKind::ArrowFunctionExpression(_)
        )
    {
        return None;
    }
    let mut uses = Vec::new();
    let mut pushes = Vec::new();
    for reference in semantic
        .scoping()
        .get_resolved_references(name.symbol_id.get()?)
    {
        if frame(semantic, reference.node_id()) != home {
            return None;
        }
        let (_, method, call) = lists::method_call(semantic, reference.node_id())?;
        match method.as_str() {
            "join" if lists::literal_separator(call)?.trim() == "," => uses.push(call.span),
            "push" => {
                let [arg] = call.arguments.as_slice() else {
                    return None;
                };
                pushes.push(arg.as_expression()?);
            }
            _ => return None,
        }
    }
    uses.first()?;
    let (first, rest) = pushes.split_first()?;
    let shape = tuple(semantic, first)?;
    for next in rest {
        if tuple(semantic, next)? != shape {
            return None;
        }
    }
    for span in uses {
        joins.insert(span, shape.clone());
    }
    Some(())
}

fn tuple(semantic: &Semantic<'_>, expr: &Expression<'_>) -> Option<String> {
    let Expression::TemplateLiteral(row) = unwrap_ts_wrappers(expr) else {
        return None;
    };
    let mut text = String::new();
    for (part, hole) in row.quasis.iter().zip(&row.expressions) {
        let part = quasi_text(part, false);
        if !part.ends_with('$') || !index(semantic, hole, 8) {
            return None;
        }
        text.push_str(&part);
        text.push('1');
    }
    text.push_str(&quasi_text(row.quasis.last()?, false));
    let mut tokens = Tokenizer::new(&PostgreSqlDialect {}, &text)
        .tokenize()
        .ok()?;
    tokens.retain(|token| {
        !matches!(
            token,
            Token::Whitespace(Whitespace::Space | Whitespace::Tab | Whitespace::Newline)
        )
    });
    let [Token::LParen, fields @ .., Token::RParen] = tokens.as_slice() else {
        return None;
    };
    fields
        .split(|t| *t == Token::Comma)
        .all(|field| {
            matches!(
                field,
                [Token::Placeholder(_)]
                    | [Token::Placeholder(_), Token::DoubleColon, Token::Word(_)]
                    | [Token::SingleQuotedString(_)]
            )
        })
        .then_some(text)
}

impl super::LocalArrays {
    /// Only direct untagged templates. The joined rows cannot change the
    /// statement boundary, and the suffix still contains the entire upsert.
    pub(in crate::embedded::walk) fn values_start(
        &self,
        argument: &Expression<'_>,
    ) -> Option<crate::embedded::QueryStart> {
        let Expression::TemplateLiteral(template) = unwrap_ts_wrappers(argument) else {
            return None;
        };
        let [Expression::CallExpression(join)] = template.expressions.as_slice() else {
            return None;
        };
        let row = self.bind_joins.get(&join.span)?;
        let [before, after] = template.quasis.as_slice() else {
            return None;
        };
        let prefix = quasi_text(before, false);
        let tokens = Tokenizer::new(&PostgreSqlDialect {}, &prefix)
            .tokenize()
            .ok()?;
        let mut words = tokens.iter().filter(|t| !matches!(t, Token::Whitespace(_)));
        if !matches!(words.next(), Some(Token::Word(w)) if w.keyword == sqlparser::keywords::Keyword::INSERT)
            || !matches!(words.next_back(), Some(Token::Word(w)) if w.keyword == sqlparser::keywords::Keyword::VALUES)
        {
            return None;
        }
        let sql = format!("{prefix}{row}{}", quasi_text(after, false));
        insert::simple(&sql).then_some(crate::embedded::QueryStart {
            bind_rows_only: true,
            sql,
            open: false,
        })
    }
}

/// A typed parameter or a replaceable push method cannot prove that a raw
/// interpolation prints digits. Array literals always have a numeric length.
fn index(semantic: &Semantic<'_>, expr: &Expression<'_>, depth: u8) -> bool {
    let Some(depth) = depth.checked_sub(1) else {
        return false;
    };
    match unwrap_ts_wrappers(expr) {
        Expression::NumericLiteral(n) => n.value.fract() == 0.0 && n.value < 1e6,
        Expression::BinaryExpression(b) => {
            matches!(
                b.operator,
                BinaryOperator::Addition | BinaryOperator::Subtraction
            ) && index(semantic, &b.left, depth)
                && index(semantic, &b.right, depth)
        }
        Expression::StaticMemberExpression(m) => {
            !m.optional
                && m.property.name == "length"
                && matches!(
                    init(semantic, &m.object),
                    Some(Expression::ArrayExpression(_))
                )
        }
        Expression::Identifier(_) => {
            init(semantic, expr).is_some_and(|e| index(semantic, e, depth))
        }
        _ => false,
    }
}

fn init<'s>(semantic: &'s Semantic<'s>, expr: &Expression<'_>) -> Option<&'s Expression<'s>> {
    let Expression::Identifier(id) = unwrap_ts_wrappers(expr) else {
        return None;
    };
    let node = numbers::declaration(semantic, id)?;
    let AstKind::VariableDeclarator(d) = semantic.nodes().kind(node) else {
        return None;
    };
    if !is_const(semantic, node) || !matches!(d.id, BindingPattern::BindingIdentifier(_)) {
        return None;
    }
    d.init.as_ref().map(unwrap_ts_wrappers)
}
