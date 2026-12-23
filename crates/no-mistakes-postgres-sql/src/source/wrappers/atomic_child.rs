use super::{
    atomic, diagnostic, finalize, keyword, Context, Keyword, Parser, PostgresSqlFunction,
    Statement, Token, TokenWithSpan,
};
use crate::source::types::{PostgresSqlDiagnostic, PostgresSqlStatement, PostgresSqlStatementKind};

/// A nested declaration continues on the same prepared parser and token stream.
pub(super) fn function(
    statement: Option<&Statement>,
    parser: &mut Parser<'_>,
    context: &Context<'_, '_>,
    depth: usize,
) -> Option<PostgresSqlFunction> {
    let Some(Statement::CreateFunction(value)) = statement else {
        return None;
    };
    if !keyword(&parser.peek_token().token, Keyword::BEGIN) {
        return None;
    }
    Some(collect(value, parser, context, depth + 1))
}

/// Put a nested routine's facts on its statement, keeping a header diagnostic.
pub(super) fn attach(
    child: &mut PostgresSqlStatement,
    statement: &Statement,
    function: PostgresSqlFunction,
    tokens: &[TokenWithSpan],
    context: &Context<'_, '_>,
) -> Option<PostgresSqlDiagnostic> {
    // `function` above returned facts, so both of these hold.
    let Statement::CreateFunction(value) = statement else {
        return None;
    };
    let start = tokens
        .iter()
        .find(|token| !matches!(token.token, Token::Whitespace(_)))?;
    let error = match context.routine(start.span.start, value, function) {
        Ok(facts) => {
            child.facts = facts;
            None
        }
        Err(error) => {
            // A rejected header declares nothing.
            child.facts = PostgresSqlStatementKind::Other;
            Some(diagnostic(&error, Some(child.span.clone())))
        }
    };
    finalize(&mut child.facts, &child.span);
    error
}

/// Synthetic conflict delimiters never end an original child occurrence.
pub(super) fn recover(
    parser: &mut Parser<'_>,
    start: usize,
    end: usize,
    markers: &[sqlparser::tokenizer::Location],
) {
    if super::super::recovery::rewind_to_delimiter(parser, start, markers) {
        return;
    }
    while parser.index() < end && parser.peek_token().token != Token::EOF {
        let token = parser.peek_token();
        if token.token == Token::SemiColon && markers.binary_search(&token.span.start).is_err() {
            break;
        }
        parser.next_token();
    }
}

pub(super) fn collect(
    value: &sqlparser::ast::CreateFunction,
    parser: &mut Parser<'_>,
    context: &Context<'_, '_>,
    depth: usize,
) -> PostgresSqlFunction {
    let mut function = super::super::ddl::function(value, context.locations);
    if keyword(&parser.peek_token().token, Keyword::BEGIN) {
        if value.function_body.is_some() {
            atomic::discard(parser);
            function.wrapper.diagnostics.push(diagnostic(
                "Conflicting function bodies are unsupported; original AS body retained",
                None,
            ));
        } else {
            let sql_language = value.language.as_ref().is_none_or(|language| {
                language.value == "sql"
                    || language.quote_style.is_none() && language.value.eq_ignore_ascii_case("sql")
            });
            atomic::collect(&mut function, parser, context, depth, sql_language);
        }
    }
    function
}
