use super::{column, word, Parser, ParserError, Token, K};
use crate::source::insert::parsing::{self, ConflictFacts};
use crate::source::{
    alter, constraint_spans,
    expressions::name,
    locations::Locations,
    types::{PostgresSqlAlterOperation as Operation, PostgresSqlStatementKind as Kind},
};
use sqlparser::{
    ast::{AlterTableOperation, Statement},
    tokenizer::{Location, Span},
};
use std::ops::ControlFlow;

type Parsed = ControlFlow<Kind, (Statement, Option<ConflictFacts>)>;

// Some PostgreSQL actions have no sqlparser AST variant. Project each action
// separately so that typed neighbors keep their facts and exact source spans.
pub(in crate::source) fn alter_ddl(
    parser: &mut Parser<'_>,
    locations: &Locations<'_>,
    markers: &[Location],
) -> Result<Parsed, ParserError> {
    if !parser.peek_keyword(K::ALTER)
        || !matches!(&parser.peek_nth_token_ref(1).token,
        Token::Word(w) if matches!(w.keyword, K::INDEX | K::TABLE))
    {
        return parsing::parse(parser, markers).map(ControlFlow::Continue);
    }
    if let Some(stmt) = parser.maybe_parse(|p| {
        let stmt = p.parse_statement()?;
        if !matches!(p.peek_token_ref().token, Token::SemiColon | Token::EOF) {
            return p.expected("statement delimiter", p.peek_token());
        }
        Ok(stmt)
    })? {
        if let Statement::AlterTable(table) = &stmt {
            for operation in &table.operations {
                validate(operation)?;
            }
        }
        return Ok(ControlFlow::Continue((stmt, None)));
    }
    parser.next_token();
    let index = parser.parse_keyword(K::INDEX);
    if !index {
        parser.next_token();
    }
    parse(parser, locations, index).map(ControlFlow::Break)
}

fn validate(operation: &AlterTableOperation) -> Result<(), ParserError> {
    if let AlterTableOperation::AddConstraint { constraint, .. } = operation {
        super::constraint::validate(constraint)?;
    }
    Ok(())
}

fn parse(
    parser: &mut Parser<'_>,
    locations: &Locations<'_>,
    index: bool,
) -> Result<Kind, ParserError> {
    if parser.parse_keywords(&[K::ALL, K::IN, K::TABLESPACE]) {
        parser.parse_identifier()?;
        if parser.parse_keywords(&[K::OWNED, K::BY]) {
            parser.parse_comma_separated(|p| p.parse_identifier())?;
        }
        parser.expect_keywords(&[K::SET, K::TABLESPACE])?;
        parser.parse_identifier()?;
        let _ = parser.parse_keyword(K::NOWAIT);
        return Ok(Kind::Other);
    }
    let _ = parser.parse_keywords(&[K::IF, K::EXISTS]);
    if index {
        parser.parse_object_name(false)?;
        index_action(parser)?;
        return Ok(Kind::Other);
    }
    let _ = parser.parse_keyword(K::ONLY);
    let table = parser.parse_object_name(false)?;
    actions(parser, locations, name(&table))
}

fn actions(
    parser: &mut Parser<'_>,
    locations: &Locations<'_>,
    table: crate::source::PostgresSqlName,
) -> Result<Kind, ParserError> {
    let operations = parser.parse_comma_separated(|p| {
        let start = p.peek_token_ref().span.start;
        let first = p.index();
        if p.maybe_parse(extra_action)?.is_some() {
            let end = p.get_current_token().span.end;
            let Some(span) = locations.span(Span { start, end }) else {
                return p.expected("ALTER action span", p.peek_token());
            };
            return Ok(Operation::Other {
                sql: locations.slice(&span).to_owned(),
            });
        }
        let operation = if let Some(op) = p.maybe_parse(super::constraint::add)? {
            op
        } else if let Some(op) = p.maybe_parse(column::collated_type)? {
            op
        } else {
            p.parse_alter_table_operation()?
        };
        validate(&operation)?;
        let tokens = (first..p.index())
            .map(|i| p.token_at(i).clone())
            .collect::<Vec<_>>();
        let range = (0, tokens.len());
        let options = match &operation {
            AlterTableOperation::AddColumn { column_def, .. } => {
                constraint_spans::column_span_in_range(column_def, &tokens, range, locations)
            }
            _ => vec![],
        };
        let span = constraint_spans::alter_span(0, &operation, &tokens, &[range], locations);
        Ok(alter::alter(&operation, locations, span, options))
    })?;
    Ok(Kind::AlterTable { table, operations })
}

fn extra_action(parser: &mut Parser<'_>) -> Result<(), ParserError> {
    if parser.parse_keyword(K::ADD) {
        super::constraint::not_null(parser)?;
        let _ = parser.parse_keywords(&[K::NOT, K::VALID]);
    } else if parser.parse_keywords(&[K::ALTER, K::CONSTRAINT]) {
        parser.parse_identifier()?;
        if parser.parse_keyword(K::INHERIT) || parser.parse_keywords(&[K::NO, K::INHERIT]) {
            return Ok(());
        }
        let start = parser.index();
        if !parser.parse_keyword(K::DEFERRABLE) {
            let _ = parser.parse_keywords(&[K::NOT, K::DEFERRABLE]);
        }
        if parser.parse_keyword(K::INITIALLY) {
            parser.expect_one_of_keywords(&[K::DEFERRED, K::IMMEDIATE])?;
        }
        if !parser.parse_keyword(K::ENFORCED) {
            let _ = parser.parse_keywords(&[K::NOT, K::ENFORCED]);
        }
        if parser.index() == start {
            return parser.expected("constraint attribute", parser.peek_token());
        }
    } else if parser.parse_keyword(K::ALTER) {
        let _ = parser.parse_keyword(K::COLUMN);
        parser.parse_identifier()?;
        column::action(parser)?;
    } else if parser.parse_keywords(&[K::CLUSTER, K::ON])
        || parser.parse_keywords(&[K::SET, K::SCHEMA])
        || parser.parse_keywords(&[K::SET, K::TABLESPACE])
        || parser.parse_keywords(&[K::SET, K::ACCESS, K::METHOD])
    {
        parser.parse_identifier()?;
    } else if parser.parse_keywords(&[K::SET, K::WITHOUT]) {
        if !parser.parse_keyword(K::CLUSTER) && !word(parser, "OIDS") {
            return parser.expected("CLUSTER or OIDS", parser.peek_token());
        }
    } else if parser.parse_keyword(K::OF) {
        parser.parse_object_name(false)?;
    } else {
        parser.expect_keywords(&[K::NOT, K::OF])?;
    }
    Ok(())
}

fn index_action(parser: &mut Parser<'_>) -> Result<(), ParserError> {
    if parser.parse_keywords(&[K::SET, K::TABLESPACE]) {
        parser.parse_identifier()?;
    } else if parser.parse_keyword(K::SET) {
        parser.parse_parenthesized(|p| p.parse_comma_separated(|p| p.parse_sql_option()))?;
    } else if parser.parse_keyword(K::RESET) {
        parser.parse_parenthesized(|p| p.parse_comma_separated(|p| p.parse_object_name(false)))?;
    } else if parser.parse_keyword(K::ALTER) {
        let _ = parser.parse_keyword(K::COLUMN);
        parser.parse_literal_uint()?;
        parser.expect_keywords(&[K::SET, K::STATISTICS])?;
        column::integer(parser)?;
    } else {
        let _ = parser.parse_keyword(K::NO);
        parser.expect_keywords(&[K::DEPENDS, K::ON, K::EXTENSION])?;
        parser.parse_identifier()?;
    }
    Ok(())
}
