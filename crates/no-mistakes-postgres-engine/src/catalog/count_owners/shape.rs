use no_mistakes_postgres_sql::idents::{ident_key, relation_suffix_key, unwrap_expr};
use sqlparser::ast::{
    AssignmentTarget, BinaryOperator, Expr, ReturnStatementValue, Statement, TableFactor,
    TableInheritance, TableWithJoins, Value,
};
use sqlparser::dialect::PostgreSqlDialect;
use sqlparser::keywords::Keyword;
use sqlparser::parser::Parser;
use sqlparser::tokenizer::Token;

mod grouped;
pub(in crate::catalog) use grouped::{grouped_count, grouped_count_equivalent};
#[cfg(test)]
mod tests;

pub(super) struct Increment {
    pub table: String,
    pub counter: String,
    pub parent_key: String,
    pub source_key: String,
}

pub(super) fn plain_block(body: &str) -> Option<Vec<Statement>> {
    let mut parser = Parser::new(&PostgreSqlDialect {}).try_with_sql(body).ok()?;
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

pub(super) fn increment(statements: &[Statement]) -> Option<Increment> {
    let [Statement::Update(update), Statement::Return(result)] = statements else {
        return None;
    };
    let ReturnStatementValue::Expr(value) = result.value.as_ref()?;
    let plain_return = match unwrap_expr(value) {
        Expr::Identifier(row) => ident_key(row) == "new",
        Expr::Value(value) => value.value == Value::Null,
        _ => false,
    };
    let (table, qualifier) = relation(&update.table)?;
    if update.from.is_some()
        || update.returning.is_some()
        || !plain_return
        || relation_suffix_key(&table) == table
    {
        return None;
    }
    let [assignment] = update.assignments.as_slice() else {
        return None;
    };
    let AssignmentTarget::ColumnName(target) = &assignment.target else {
        return None;
    };
    let [column] = target.0.as_slice() else {
        return None;
    };
    let counter = ident_key(column.as_ident()?);
    let Expr::BinaryOp {
        left,
        op: BinaryOperator::Plus,
        right,
    } = unwrap_expr(&assignment.value)
    else {
        return None;
    };
    if column_name(left, &qualifier).as_deref() != Some(&counter)
        || !matches!(unwrap_expr(right), Expr::Value(value) if matches!(&value.value, Value::Number(number, _) if number == "1"))
    {
        return None;
    }
    let Expr::BinaryOp {
        left,
        op: BinaryOperator::Eq,
        right,
    } = unwrap_expr(update.selection.as_ref()?)
    else {
        return None;
    };
    let (parent_key, source_key) =
        key_pair(left, right, &qualifier).or_else(|| key_pair(right, left, &qualifier))?;
    Some(Increment {
        table,
        counter,
        parent_key,
        source_key,
    })
}

fn relation(table: &TableWithJoins) -> Option<(String, String)> {
    let TableFactor::Table {
        name,
        alias,
        args: None,
        sample: None,
        inheritance,
        ..
    } = &table.relation
    else {
        return None;
    };
    if !table.joins.is_empty() || matches!(inheritance, Some(TableInheritance::Only { .. })) {
        return None;
    }
    let qualifier = match alias {
        Some(alias) if alias.columns.is_empty() => ident_key(&alias.name),
        Some(_) => return None,
        None => ident_key(name.0.last()?.as_ident()?),
    };
    Some((name.to_string(), qualifier))
}

fn column_name(expr: &Expr, qualifier: &str) -> Option<String> {
    match unwrap_expr(expr) {
        Expr::Identifier(name) => Some(ident_key(name)),
        Expr::CompoundIdentifier(parts) => {
            let [owner, name] = parts.as_slice() else {
                return None;
            };
            (ident_key(owner) == qualifier).then(|| ident_key(name))
        }
        _ => None,
    }
}

fn key_pair(parent: &Expr, row: &Expr, qualifier: &str) -> Option<(String, String)> {
    let Expr::CompoundIdentifier(row) = unwrap_expr(row) else {
        return None;
    };
    let [reference, key] = row.as_slice() else {
        return None;
    };
    if ident_key(reference) != "new" {
        return None;
    }
    Some((column_name(parent, qualifier)?, ident_key(key)))
}
