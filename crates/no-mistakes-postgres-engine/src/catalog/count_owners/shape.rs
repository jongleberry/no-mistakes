use no_mistakes_postgres_sql::idents::{ident_key, relation_suffix_key, unwrap_expr};
use sqlparser::ast::{
    AssignmentTarget, BinaryOperator, Expr, FunctionArg, FunctionArgExpr, FunctionArguments,
    GroupByExpr, Query, ReturnStatementValue, SelectItem, SetExpr, Statement, TableFactor,
    TableInheritance, TableWithJoins, Value,
};
use sqlparser::dialect::PostgreSqlDialect;
use sqlparser::keywords::Keyword;
use sqlparser::parser::Parser;
use sqlparser::tokenizer::Token;

pub(super) struct Increment {
    pub table: String,
    pub counter: String,
    pub parent_key: String,
    pub source_key: String,
}

pub(super) fn increment(body: &str) -> Option<Increment> {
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
    let [Statement::Update(update), Statement::Return(result)] = statements.as_slice() else {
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

pub(super) fn grouped_count(query: &Query) -> Option<(String, String)> {
    if query.with.is_some() || query.limit_clause.is_some() || query.fetch.is_some() {
        return None;
    }
    let SetExpr::Select(select) = &*query.body else {
        return None;
    };
    if select.selection.is_some() || select.having.is_some() || select.distinct.is_some() {
        return None;
    }
    let [from] = select.from.as_slice() else {
        return None;
    };
    let (table, qualifier) = relation(from)?;
    let GroupByExpr::Expressions(columns, modifiers) = &select.group_by else {
        return None;
    };
    let [key] = columns.as_slice() else {
        return None;
    };
    let key = column_name(key, &qualifier)?;
    let mut has_count = false;
    let mut has_key = false;
    for item in &select.projection {
        let expression = match item {
            SelectItem::UnnamedExpr(expr) | SelectItem::ExprWithAlias { expr, .. } => expr,
            _ => return None,
        };
        if is_count_star(expression) {
            has_count = true;
        } else if column_name(expression, &qualifier).as_ref() == Some(&key) {
            has_key = true;
        } else {
            return None;
        }
    }
    (modifiers.is_empty() && has_key && has_count).then_some((table, key))
}

fn is_count_star(expression: &Expr) -> bool {
    let Expr::Function(function) = unwrap_expr(expression) else {
        return false;
    };
    let [name] = function.name.0.as_slice() else {
        return false;
    };
    name.as_ident()
        .is_some_and(|name| ident_key(name) == "count")
        && function.filter.is_none()
        && function.over.is_none()
        && matches!(&function.args, FunctionArguments::List(list)
            if list.duplicate_treatment.is_none() && list.clauses.is_empty()
            && matches!(list.args.as_slice(), [FunctionArg::Unnamed(FunctionArgExpr::Wildcard)]))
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
