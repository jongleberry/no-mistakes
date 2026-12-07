use super::super::keyword_of;
use super::super::LocatedStatement;
use sqlparser::ast::{AlterTableOperation, Expr, ForValues, ObjectName, Partition, Statement};
use sqlparser::dialect::GenericDialect;
use sqlparser::keywords::Keyword;
use sqlparser::parser::Parser;
use sqlparser::tokenizer::{Token, TokenWithSpan};

mod hash;
use hash::hash_bound;

// sqlparser 0.64 parses PostgreSQL ATTACH/DETACH PARTITION. A concurrent detach
// inside a transaction stays untrusted. Generic recovery covers the rest.
pub(super) fn parsed(statement: Statement, allow_concurrent_detach: bool) -> Vec<LocatedStatement> {
    if !super::partition_sound::acceptable(&statement, allow_concurrent_detach) {
        return Vec::new();
    }
    let mut located = LocatedStatement::plain(statement);
    located.complete = true;
    located.partition_complete = named_partition(&located.statement);
    vec![located]
}

fn named_partition(statement: &Statement) -> bool {
    let Statement::AlterTable(table) = statement else {
        return false;
    };
    table.operations.iter().any(|operation| {
        matches!(
            operation,
            AlterTableOperation::AttachPartitionOf { .. }
                | AlterTableOperation::DetachPartitionOf { .. }
        )
    })
}
pub(super) fn recover_partition_change(
    chunk: &[Token],
    original: Option<&[TokenWithSpan]>,
    allow_concurrent_detach: bool,
) -> Option<(Statement, bool)> {
    let dialect = GenericDialect {};
    let mut parser = match original {
        Some(tokens) => {
            let mut tokens = tokens.to_vec();
            crate::source::conceal_body_keyword(&mut tokens);
            Parser::new(&dialect).with_tokens_with_locations(tokens)
        }
        None => {
            let mut tokens: Vec<TokenWithSpan> =
                chunk.iter().cloned().map(TokenWithSpan::wrap).collect();
            crate::source::conceal_body_keyword(&mut tokens);
            Parser::new(&dialect).with_tokens_with_locations(tokens)
        }
    };
    let mut statement = parser.parse_statement().ok()?;
    let Statement::AlterTable(table) = &mut statement else {
        return None;
    };
    let [operation] = table.operations.as_mut_slice() else {
        return None;
    };
    let partition = match operation {
        AlterTableOperation::AttachPartition { partition } => {
            if let RecoveredBounds::Hash(for_values) = partition_bound_suffix(&mut parser)? {
                let partition = match partition {
                    Partition::Expr(Expr::Identifier(ident)) => {
                        ObjectName::from(vec![ident.clone()])
                    }
                    Partition::Expr(Expr::CompoundIdentifier(idents)) => {
                        ObjectName::from(idents.clone())
                    }
                    _ => return None,
                };
                *operation = AlterTableOperation::AttachPartitionOf {
                    partition,
                    for_values,
                };
                return Some((statement, true));
            }
            partition
        }
        AlterTableOperation::DetachPartition { partition } => {
            let next = parser.peek_token().token;
            if !matches!(next, Token::EOF) {
                if !matches!(next, Token::Word(ref word) if word.quote_style.is_none()
                    && (word.value.eq_ignore_ascii_case("CONCURRENTLY")
                        || word.value.eq_ignore_ascii_case("FINALIZE")))
                {
                    return None;
                }
                parser.next_token();
                if !allow_concurrent_detach
                    && matches!(next, Token::Word(ref word) if word.value.eq_ignore_ascii_case("CONCURRENTLY"))
                {
                    return None;
                }
                if !matches!(parser.peek_token().token, Token::EOF) {
                    return None;
                }
            }
            partition
        }
        _ => return None,
    };
    let named = matches!(
        partition,
        Partition::Expr(Expr::Identifier(_) | Expr::CompoundIdentifier(_))
    );
    Some((statement, named))
}

enum RecoveredBounds {
    Generic,
    Hash(ForValues),
}

// The generic dialect stops after the partition name. Validate the remaining
// PostgreSQL bound syntax without broadening recovery to unrelated ALTER TABLE SQL.
fn partition_bound_suffix(parser: &mut Parser) -> Option<RecoveredBounds> {
    let bounds = if keyword_of(&parser.peek_token().token) == Some(Keyword::DEFAULT) {
        parser.next_token();
        RecoveredBounds::Generic
    } else {
        if keyword_of(&parser.next_token().token) != Some(Keyword::FOR)
            || keyword_of(&parser.next_token().token) != Some(Keyword::VALUES)
        {
            return None;
        }
        match keyword_of(&parser.next_token().token) {
            Some(Keyword::FROM) => {
                let lower = bound_expressions(parser, true)?;
                if keyword_of(&parser.next_token().token) != Some(Keyword::TO)
                    || bound_expressions(parser, true)? != lower
                {
                    return None;
                }
                RecoveredBounds::Generic
            }
            Some(Keyword::IN) => {
                bound_expressions(parser, false)?;
                RecoveredBounds::Generic
            }
            Some(Keyword::WITH) => RecoveredBounds::Hash(hash_bound(parser)?),
            _ => return None,
        }
    };
    matches!(parser.peek_token().token, Token::EOF).then_some(bounds)
}

// Parse complete comma-separated bound expressions instead of treating balanced
// parentheses as proof that PostgreSQL could execute the ownership transition.
fn bound_expressions(parser: &mut Parser, allow_sentinels: bool) -> Option<usize> {
    if parser.next_token().token != Token::LParen {
        return None;
    }
    let mut count = 0;
    loop {
        match keyword_of(&parser.peek_token().token) {
            Some(Keyword::MINVALUE | Keyword::MAXVALUE) if allow_sentinels => {
                parser.next_token();
            }
            Some(Keyword::MINVALUE | Keyword::MAXVALUE) => return None,
            _ => {
                parser.parse_expr().ok()?;
            }
        }
        count += 1;
        match parser.next_token().token {
            Token::Comma => continue,
            Token::RParen => return Some(count),
            _ => return None,
        }
    }
}

#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
mod tests;
