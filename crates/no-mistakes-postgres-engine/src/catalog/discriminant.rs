use super::{CatalogTable, SchemaCatalog, TriggerEvent, TriggerTiming};
use no_mistakes_postgres_sql::idents::{ident_key, unwrap_expr};
use sqlparser::ast::{
    Expr, GroupByExpr, RaiseStatementValue, ReturnStatementValue, SelectItem, SetExpr, Statement,
    TableFactor, TableInheritance, Value,
};
use sqlparser::dialect::PostgreSqlDialect;
use sqlparser::keywords::Keyword;
use sqlparser::parser::Parser;
use sqlparser::tokenizer::{Token, Tokenizer};

mod predicates;

#[derive(Debug)]
pub(super) struct Guard {
    relation: String,
    parent_column: String,
    child_column: String,
}

impl SchemaCatalog {
    pub fn discriminant_triggers<'a>(
        &'a self,
        table: &'a CatalogTable,
    ) -> impl Iterator<Item = &'a str> {
        table.triggers.iter().filter_map(move |trigger| {
            if trigger.timing != TriggerTiming::Before
                || !trigger.for_each_row
                || trigger.when.is_some()
                || !trigger
                    .events
                    .iter()
                    .all(|event| matches!(event, TriggerEvent::Insert | TriggerEvent::Update))
            {
                return None;
            }
            let identity = self
                .trigger_function_identities
                .get(&table.name)?
                .get(&trigger.name)?;
            let columns = self.projections().discriminant_functions.get_or_init(|| {
                self.functions()
                    .filter(|function| {
                        function.returns_trigger && function.language.as_deref() == Some("plpgsql")
                    })
                    .filter_map(|function| {
                        Some((
                            super::names::normalize_table_name(&function.name),
                            discriminant_column(function.body.as_deref()?)?,
                        ))
                    })
                    .collect()
            });
            let (schema, bare) = super::names::split_key(identity);
            let guard = columns.get(identity).or_else(|| {
                if schema.as_deref()? != self.declared_schema()? {
                    return None;
                }
                let bare = format!("\"{}\"", bare.replace('"', "\"\""));
                columns.get(&super::names::normalize_table_name(&bare))
            })?;
            let parent = self.relation(&guard.relation)?;
            let valid_parent = parent
                .columns
                .iter()
                .any(|column| column.name == guard.parent_column)
                && parent.columns.iter().any(|column| column.name == "id");
            let valid_child = table
                .columns
                .iter()
                .any(|column| column.name == guard.child_column);
            (valid_parent && valid_child).then_some(trigger.name.as_str())
        })
    }
}

fn discriminant_column(body: &str) -> Option<Guard> {
    let statements = parse_guard_body(body)?;
    let [Statement::If(guard), Statement::Return(result)] = statements.as_slice() else {
        return None;
    };
    if !guard.elseif_blocks.is_empty()
        || guard.else_block.is_some()
        || !matches!(&result.value, Some(ReturnStatementValue::Expr(Expr::Identifier(new))) if ident_key(new) == "new")
    {
        return None;
    }
    let [Statement::Raise(error)] = guard.if_block.statements().as_slice() else {
        return None;
    };
    if !matches!(&error.value, Some(RaiseStatementValue::Expr(value)) if text_literal(value)) {
        return None;
    }
    let Expr::Exists {
        subquery,
        negated: true,
    } = unwrap_expr(guard.if_block.condition.as_ref()?)
    else {
        return None;
    };
    let SetExpr::Select(select) = &*subquery.body else {
        return None;
    };
    let [from] = select.from.as_slice() else {
        return None;
    };
    let TableFactor::Table {
        name,
        alias,
        args: None,
        sample: None,
        inheritance,
        ..
    } = &from.relation
    else {
        return None;
    };
    if subquery.with.is_some()
        || subquery.order_by.is_some()
        || !subquery.locks.is_empty()
        || subquery.limit_clause.is_some()
        || subquery.fetch.is_some()
        || !from.joins.is_empty()
        || matches!(inheritance, Some(TableInheritance::Only { .. }))
        || !select.named_window.is_empty()
        || select.having.is_some()
        || !matches!(&select.group_by, GroupByExpr::Expressions(keys, modifiers) if keys.is_empty() && modifiers.is_empty())
        || select.distinct.is_some()
        || !matches!(&select.projection[..], [SelectItem::UnnamedExpr(Expr::Value(value))] if matches!(value.value, Value::Number(..)))
    {
        return None;
    }
    let qualifier = match alias {
        Some(alias) if alias.columns.is_empty() => ident_key(&alias.name),
        Some(_) => return None,
        None => ident_key(name.0.last()?.as_ident()?),
    };
    if qualifier == "new" {
        return None;
    }
    let (child_column, parent_column) =
        predicates::columns(select.selection.as_ref()?, &qualifier)?;
    Some(Guard {
        relation: name.to_string(),
        parent_column,
        child_column,
    })
}

fn parse_guard_body(body: &str) -> Option<Vec<Statement>> {
    let dialect = PostgreSqlDialect {};
    let tokens: Vec<_> = Tokenizer::new(&dialect, body)
        .tokenize()
        .ok()?
        .into_iter()
        .filter(|token| !matches!(token, Token::Whitespace(_)))
        .collect();
    let mut parser = Parser::new(&dialect).with_tokens(exception_tokens(tokens)?);
    if !parser.parse_keyword(Keyword::BEGIN) {
        return None;
    }
    let Statement::StartTransaction {
        statements,
        exception: None,
        ..
    } = parser.parse_begin_exception_end().ok()?
    else {
        return None;
    };
    let _ = parser.consume_token(&Token::SemiColon);
    if parser.peek_token().token != Token::EOF {
        return None;
    }
    Some(statements)
}

fn exception_tokens(tokens: Vec<Token>) -> Option<Vec<Token>> {
    let mut tokens = tokens.into_iter().peekable();
    let mut parsed = Vec::new();
    let mut explicit_exceptions = 0;
    while let Some(token) = tokens.next() {
        if word(&token, Keyword::RAISE)
            && tokens
                .next_if(|next| word(next, Keyword::EXCEPTION))
                .is_some()
        {
            explicit_exceptions += 1;
        }
        parsed.push(token);
    }
    (explicit_exceptions == 1).then_some(parsed)
}

fn word(token: &Token, keyword: Keyword) -> bool {
    matches!(token, Token::Word(word) if word.quote_style.is_none() && word.keyword == keyword)
}

fn text_literal(expr: &Expr) -> bool {
    matches!(expr, Expr::Value(value) if matches!(&value.value, Value::SingleQuotedString(_) | Value::EscapedStringLiteral(_) | Value::DollarQuotedString(_)))
}
