use super::super::super::LocatedStatement;
use super::super::{partition, partition_sound, queries};
use super::{guarded_prefix, keyword_of, next_non_ws, start_in, utility_start, Keyword, Token};

pub(in crate::parse::lenient::recover) fn recover(
    tokens: &[Token],
    original: Option<&[sqlparser::tokenizer::TokenWithSpan]>,
    allow_concurrent_detach: bool,
    procedural_body: bool,
) -> Option<LocatedStatement> {
    use sqlparser::{parser::Parser, tokenizer::TokenWithSpan};
    // A row-lock UPDATE belongs to the validated loop header, never its action.
    let action = procedural_body
        .then(|| {
            queries::loop_action_start(tokens)
                .unwrap_or_else(|()| queries::loop_header::fallback_action_start(tokens))
        })
        .flatten();
    let start = action.map_or_else(
        || start_in(tokens, procedural_body, false),
        |at| start_in(&tokens[at..], procedural_body, true).map(|start| at + start),
    )?;
    // Statements that are complete on their own after a procedural prefix.
    let is_own_action = procedural_body
        && matches!(
            keyword_of(&tokens[start]),
            Some(Keyword::COMMIT | Keyword::ROLLBACK | Keyword::SET | Keyword::LOCK)
        );
    if action.is_some_and(|at| !guarded_prefix(&tokens[at..start], is_own_action)) {
        return None;
    }
    let mut located = match original {
        Some(tokens) => tokens[start..].to_vec(),
        None => tokens[start..]
            .iter()
            .cloned()
            .map(TokenWithSpan::wrap)
            .collect(),
    };
    crate::parse::ddl_compat::normalize(&mut located);
    crate::source::conceal_body_keyword(&mut located);
    let mut parser =
        Parser::new(crate::source::dialect_for(&located)).with_tokens_with_locations(located);
    let policy_start = parser.peek_token().span.start;
    // Preserve the PostgreSQL partition name and bound on guarded SQL.
    let Ok(statement) = parser.parse_statement() else {
        return partition::recover_partition_change(
            &tokens[start..],
            original.map(|tokens| &tokens[start..]),
            allow_concurrent_detach,
        )
        .map(|(change, _)| LocatedStatement::plain(change));
    };
    if procedural_body {
        if let sqlparser::ast::Statement::CreateTable(table) = &statement {
            if table.temporary
                && (!crate::parse::lenient::pg_ast::valid(&statement)
                    || (table.query.is_some() && !table.columns.is_empty()))
            {
                return None;
            }
        }
    }
    let partition_complete = partition_sound::has_pg_partition(&statement);
    if partition_complete
        && (parser.peek_token().token != Token::EOF
            || !partition_sound::acceptable(&statement, allow_concurrent_detach))
    {
        return None;
    }
    let utility = utility_start(tokens, start, procedural_body) || is_own_action;
    if (utility || action.is_some()) && parser.peek_token().token != Token::EOF {
        return None;
    }
    if invalid_foreign_rename(&tokens[start..], &statement) {
        return None;
    }
    let mut located = LocatedStatement::plain(statement);
    // A validated procedural prefix can belong to the recovered utility action.
    located.complete = utility && (procedural_body || next_non_ws(tokens, 0) == Some(start));
    located.policy_start = Some(policy_start);
    located.partition_complete = partition_complete;
    Some(located)
}

fn invalid_foreign_rename(tokens: &[Token], statement: &sqlparser::ast::Statement) -> bool {
    let mut code = tokens
        .iter()
        .filter(|token| !matches!(token, Token::Whitespace(_)));
    let word = |token: Option<&Token>, expected: &str| matches!(token, Some(Token::Word(w)) if w.quote_style.is_none() && w.value.eq_ignore_ascii_case(expected));
    if !(word(code.next(), "ALTER") && word(code.next(), "FOREIGN") && word(code.next(), "TABLE")) {
        return false;
    }
    let sqlparser::ast::Statement::AlterTable(alter) = statement else {
        return false;
    };
    alter.operations.iter().any(|op| {
        matches!(
            op,
            sqlparser::ast::AlterTableOperation::RenameTable {
                table_name: sqlparser::ast::RenameTableNameKind::To(name)
                    | sqlparser::ast::RenameTableNameKind::As(name),
            } if name.0.len() != 1
        )
    })
}
