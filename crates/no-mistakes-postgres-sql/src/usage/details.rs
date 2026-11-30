use super::SqlCatalogUsage;
use crate::idents::{ident_key, object_name_identity, relation_part_key, unwrap_expr};
use sqlparser::ast::{
    ArrayElemTypeDef, CopySource, CreateFunction, CreateFunctionBody, DataType, Expr, FunctionArg,
    FunctionArgExpr, Insert, JoinConstraint, JoinOperator, SelectItem, Statement, Table,
    TableFactor, TableObject, TableWithJoins, Value, Visit,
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

pub(super) fn join_reads(
    table: &TableWithJoins,
    columns: &mut BTreeSet<String>,
    whole_row: &mut bool,
) {
    if let TableFactor::NestedJoin {
        table_with_joins, ..
    } = &table.relation
    {
        join_reads(table_with_joins, columns, whole_row);
    }
    for join in &table.joins {
        if let TableFactor::NestedJoin {
            table_with_joins, ..
        } = &join.relation
        {
            join_reads(table_with_joins, columns, whole_row);
        }
        use JoinOperator::*;
        let constraint = match &join.join_operator {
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
            _ => continue,
        };
        *whole_row |= matches!(constraint, JoinConstraint::Natural);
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

pub(super) fn has_qualified_star(args: &[FunctionArg]) -> bool {
    args.iter().any(|argument| {
        let value = match argument {
            FunctionArg::Named { arg, .. }
            | FunctionArg::ExprNamed { arg, .. }
            | FunctionArg::Unnamed(arg) => arg,
        };
        matches!(value, FunctionArgExpr::QualifiedWildcard(_))
    })
}

pub(super) fn routine(function: &CreateFunction) -> Option<SqlCatalogUsage> {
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
    let _ = body.visit(&mut usage);
    Some(usage.finish())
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
            usage.has_wildcard |= columns.is_empty();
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

pub(super) fn insert_qualifier(insert: &Insert) -> Option<String> {
    if let Some(alias) = &insert.table_alias {
        return Some(ident_key(&alias.alias));
    }
    let TableObject::TableName(table) = &insert.table else {
        return None;
    };
    table.0.last()?.as_ident().map(ident_key)
}

pub(super) fn read_table(usage: &mut SqlCatalogUsage, table: &Table) {
    let Some(name) = &table.table_name else {
        return;
    };
    let name = relation_part_key(&ident_key(name));
    let relation = match &table.schema_name {
        Some(schema) => format!("{}.{name}", relation_part_key(&ident_key(schema))),
        None => name,
    };
    usage.relations.insert(relation);
    usage.has_wildcard = true;
}

pub(super) fn wildcards(items: &[SelectItem]) -> bool {
    items.iter().any(|item| {
        matches!(
            item,
            SelectItem::Wildcard(_) | SelectItem::QualifiedWildcard(_, _)
        )
    })
}
