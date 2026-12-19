use super::SqlCatalogUsage;
use crate::erased_visit::VisitErased;
use crate::idents::{ident_key, object_name_identity, relation_part_key, unwrap_expr};
use sqlparser::ast::{
    ArrayElemTypeDef, CopySource, CreateFunction, CreateFunctionBody, DataType, Expr, FunctionArg,
    FunctionArgExpr, JoinConstraint, JoinOperator, ObjectName, Statement, Table, TableFactor,
    TableWithJoins, Value,
};
use std::collections::BTreeSet;

pub(super) fn type_reference(kind: &DataType) -> Option<String> {
    match kind {
        DataType::Custom(name, _) => Some(object_name_identity(name)),
        DataType::Array(
            ArrayElemTypeDef::AngleBracket(element)
            | ArrayElemTypeDef::SquareBracket(element, _)
            | ArrayElemTypeDef::Parenthesis(element)
            | ArrayElemTypeDef::ParenthesisNotNull(element)
            | ArrayElemTypeDef::Qualified(element, _),
        ) => type_reference(element),
        _ => None,
    }
}

pub fn join_reads(table: &TableWithJoins, columns: &mut BTreeSet<String>) {
    if let TableFactor::NestedJoin {
        table_with_joins, ..
    } = &table.relation
    {
        join_reads(table_with_joins, columns);
    }
    for join in &table.joins {
        if let TableFactor::NestedJoin {
            table_with_joins, ..
        } = &join.relation
        {
            join_reads(table_with_joins, columns);
        }
        let Some(constraint) = join_constraint(&join.join_operator) else {
            continue;
        };
        if let JoinConstraint::Using(names) | JoinConstraint::UsingAlias(names, _) = constraint {
            columns.extend(
                names
                    .iter()
                    .filter_map(|name| name.0.last()?.as_ident())
                    .map(ident_key),
            );
        }
    }
}

pub(crate) fn join_constraint(operator: &JoinOperator) -> Option<&JoinConstraint> {
    use JoinOperator::{
        Anti, AsOf, CrossJoin, FullOuter, Inner, Join, Left, LeftAnti, LeftOuter, LeftSemi, Right,
        RightAnti, RightOuter, RightSemi, Semi, StraightJoin,
    };
    Some(match operator {
        Join(value)
        | Inner(value)
        | Left(value)
        | LeftOuter(value)
        | Right(value)
        | RightOuter(value)
        | FullOuter(value)
        | Semi(value)
        | LeftSemi(value)
        | RightSemi(value)
        | Anti(value)
        | LeftAnti(value)
        | RightAnti(value)
        | CrossJoin(value)
        | StraightJoin(value)
        | AsOf {
            constraint: value, ..
        } => value,
        _ => return None,
    })
}

pub fn qualified_stars(args: &[FunctionArg]) -> impl Iterator<Item = &ObjectName> {
    args.iter().filter_map(|argument| {
        let value = match argument {
            FunctionArg::Named { arg, .. }
            | FunctionArg::ExprNamed { arg, .. }
            | FunctionArg::Unnamed(arg) => arg,
        };
        match value {
            FunctionArgExpr::QualifiedWildcard(name) => Some(name),
            _ => None,
        }
    })
}

pub(super) fn routine(function: &CreateFunction) -> Option<SqlCatalogUsage> {
    let mut usage = routine_body(function)?;
    for arg in function.args.iter().flatten() {
        let _ = arg.default_expr.visit_erased(&mut usage);
    }
    Some(usage)
}

fn routine_body(function: &CreateFunction) -> Option<SqlCatalogUsage> {
    let mut usage = SqlCatalogUsage::default();
    let Some(body) = &function.function_body else {
        return Some(usage);
    };
    let language = function.language.as_ref().map(ident_key);
    if !matches!(language.as_deref(), None | Some("sql" | "plpgsql")) {
        return Some(usage);
    }
    if let CreateFunctionBody::AsBeforeOptions {
        body,
        link_symbol: None,
    }
    | CreateFunctionBody::AsAfterOptions(body) = body
    {
        if let Expr::Value(value) = unwrap_expr(body) {
            let raw = match &value.value {
                Value::SingleQuotedString(body) | Value::EscapedStringLiteral(body) => body,
                Value::DollarQuotedString(body) => &body.value,
                _ => return None,
            };
            return SqlCatalogUsage::body_reads(raw, language.as_deref() == Some("plpgsql"));
        }
    }
    let _ = body.visit_erased(&mut usage);
    Some(usage)
}

pub(super) fn collect_writes(usage: &mut SqlCatalogUsage, statement: &Statement) {
    if let Statement::Copy {
        source: CopySource::Table {
            table_name,
            columns,
        },
        to,
        ..
    } = statement
    {
        let table = object_name_identity(table_name);
        usage.relations.insert(table.clone());
        if *to {
            usage.columns.extend(columns.iter().map(ident_key));
            if columns.is_empty() {
                usage.wildcard_relations.insert(table.clone());
            }
        } else if columns.is_empty() {
            usage.positional_writes.insert(table);
        } else {
            usage.writes.extend(
                columns
                    .iter()
                    .map(|column| (table.clone(), ident_key(column))),
            );
        }
        return;
    }
    if !matches!(
        statement,
        Statement::Insert(_) | Statement::Update(_) | Statement::Merge(_)
    ) {
        return;
    }
    let mut writes = Vec::new();
    crate::statements::writes::collect_statement(
        statement,
        &mut writes,
        crate::dml::writes::names::assignment_base_column_keys,
    );
    for write in writes {
        usage.relations.insert(write.table.clone());
        if matches!(write.columns, crate::SqlWriteColumns::Positional(_)) {
            usage.positional_writes.insert(write.table.clone());
        }
        if let Some(columns) = write.column_keys {
            usage.writes.extend(
                columns
                    .into_iter()
                    .map(|column| (write.table.clone(), column)),
            );
        }
    }
}

pub(super) fn read_table(usage: &mut SqlCatalogUsage, table: &Table) {
    let Some(name) = &table.table_name else {
        return;
    };
    let name = ident_key(name);
    if table.schema_name.is_none() && usage.scope.has_cte(&name) {
        return;
    }
    let name = relation_part_key(&name);
    let relation = match &table.schema_name {
        Some(schema) => format!("{}.{name}", relation_part_key(&ident_key(schema))),
        None => name,
    };
    usage.relations.insert(relation.clone());
    usage.wildcard_relations.insert(relation);
}
