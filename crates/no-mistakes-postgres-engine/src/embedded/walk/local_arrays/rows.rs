//! A loop can push any number of bind tuples. Its row count is unknown, but
//! none of those tuples can close the VALUES clause or start another statement.
use super::handle_syntax::{frame, is_const, parent};
use super::{lists, numbers, FxHashSet};
use crate::embedded::tags::quasi_text;
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{BindingIdentifier, BindingPattern, Expression, VariableDeclarator};
use oxc_ast::AstKind;
use oxc_semantic::{NodeId, Semantic};
use oxc_span::{GetSpan, Span};
use sqlparser::dialect::PostgreSqlDialect;
use sqlparser::keywords::Keyword;
use sqlparser::tokenizer::{Token, Tokenizer, Whitespace};

pub(super) fn record(
    semantic: &Semantic<'_>,
    node: NodeId,
    declaration: &VariableDeclarator<'_>,
    name: &BindingIdentifier<'_>,
    prefixes: &mut FxHashSet<Span>,
) -> Option<()> {
    let Expression::ArrayExpression(array) = unwrap_ts_wrappers(declaration.init.as_ref()?) else {
        return None;
    };
    let home = frame(semantic, node);
    if !array.elements.is_empty()
        || !matches!(
            semantic.nodes().kind(home),
            AstKind::Function(_) | AstKind::ArrowFunctionExpression(_)
        )
    {
        return None;
    }
    let mut joins = Vec::new();
    let mut pushes = Vec::new();
    for read in semantic
        .scoping()
        .get_resolved_references(name.symbol_id.get()?)
    {
        if frame(semantic, read.node_id()) != home {
            return None;
        }
        let (called, method, call) = lists::method_call(semantic, read.node_id())?;
        match method.as_str() {
            "push" => {
                let [arg] = call.arguments.as_slice() else {
                    return None;
                };
                pushes.push(arg.as_expression()?);
            }
            "join" if lists::literal_separator(call)?.trim() == "," => joins.push(called),
            _ => return None,
        }
    }
    // Do not tokenize unrelated arrays or repeated pushes per use.
    let mut bindings = joins
        .into_iter()
        .filter_map(|join| values_binding(semantic, join))
        .peekable();
    bindings.peek()?;
    pushes.first()?;
    for push in pushes {
        bind_tuple(semantic, push)?;
    }
    for binding in bindings {
        for read in semantic.scoping().get_resolved_references(binding) {
            prefixes.insert(semantic.nodes().kind(read.node_id()).span());
        }
    }
    Some(())
}

fn tokens(text: &str) -> Option<Vec<Token>> {
    let mut tokens = Tokenizer::new(&PostgreSqlDialect {}, text)
        .tokenize()
        .ok()?;
    tokens.retain(|token| {
        !matches!(
            token,
            Token::Whitespace(Whitespace::Space | Whitespace::Tab | Whitespace::Newline)
        )
    });
    Some(tokens)
}

fn bind_tuple(semantic: &Semantic<'_>, expr: &Expression<'_>) -> Option<()> {
    let Expression::TemplateLiteral(row) = unwrap_ts_wrappers(expr) else {
        return None;
    };
    let mut text = String::new();
    for (quasi, hole) in row.quasis.iter().zip(&row.expressions) {
        let part = quasi_text(quasi, false);
        if !part.ends_with('$') || !numbers::whole(semantic, hole, 8) {
            return None;
        }
        text.push_str(&part);
        text.push('1');
    }
    text.push_str(&quasi_text(row.quasis.last()?, false));
    let tokens = tokens(&text)?;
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
            )
        })
        .then_some(())
}

fn values_binding(semantic: &Semantic<'_>, join: NodeId) -> Option<oxc_semantic::SymbolId> {
    let (template, _) = parent(semantic, join);
    let AstKind::TemplateLiteral(text) = semantic.nodes().kind(template) else {
        return None;
    };
    let [before, after] = text.quasis.as_slice() else {
        return None;
    };
    if quasi_text(after, false).trim() != ")"
        || !matches!(
            tokens(&quasi_text(before, false))?.last(),
            Some(Token::Word(word)) if word.keyword == Keyword::VALUES
        )
    {
        return None;
    }
    let (node, _) = parent(semantic, template);
    let AstKind::VariableDeclarator(decl) = semantic.nodes().kind(node) else {
        return None;
    };
    let BindingPattern::BindingIdentifier(id) = &decl.id else {
        return None;
    };
    is_const(semantic, node)
        .then(|| id.symbol_id.get())
        .flatten()
}
