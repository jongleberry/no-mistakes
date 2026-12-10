use super::bindings::{relation_binding, relation_key, RelationKey};
use super::LiteralType;
use no_mistakes_postgres_sql::{
    idents::{ident_key, unwrap_expr},
    SchemaColumn, SchemaRelation, SchemaState,
};
use sqlparser::ast::{Expr, SelectItem, SetExpr, Statement, TableFactor};
use sqlparser::{dialect::PostgreSqlDialect, parser::Parser};
use std::collections::BTreeSet;

pub(super) fn column_literal_type(
    state: &SchemaState,
    relation: &RelationKey,
    column: &str,
    depth: u8,
) -> Option<LiteralType> {
    if depth >= 8 {
        return None;
    }
    let relation_object = state.relations.get(relation)?;
    if let Some(column_object) = replayed_columns(relation_object)
        .iter()
        .find(|candidate| candidate.name == column)
    {
        if let Some((schema, name)) = &column_object.enum_type {
            return Some(LiteralType::Enum(schema.clone(), name.clone()));
        }
        if !relation_object.coverage.columns.is_proven() {
            return None;
        }
        let data_type = column_object.data_type.as_str();
        if matches!(data_type, "text" | "pg_catalog.text") {
            return Some(LiteralType::Text);
        }
        // The renderer quotes application types with spaces and qualifies
        // explicitly scoped types. A trailing array suffix is significant.
        let base = data_type
            .split_once('(')
            .filter(|(_, modifier)| modifier.ends_with(')'))
            .map_or(data_type, |(base, _)| base);
        return matches!(base, "character varying" | "pg_catalog.varchar")
            .then_some(LiteralType::Varchar);
    }
    let (source_relation, source_column) = view_output_source(state, relation_object, column)?;
    column_literal_type(state, &source_relation, &source_column, depth + 1)
        .filter(|kind| matches!(kind, LiteralType::Enum(..)))
}

pub(super) fn column_exists(
    state: &SchemaState,
    relation: &RelationKey,
    column: &str,
    depth: u8,
) -> bool {
    if depth >= 8 {
        return false;
    }
    let Some(relation_object) = state.relations.get(relation) else {
        return false;
    };
    if replayed_columns(relation_object)
        .iter()
        .any(|candidate| candidate.name == column)
    {
        return true;
    }
    view_output_source(state, relation_object, column).is_some_and(
        |(source_relation, source_column)| {
            column_exists(state, &source_relation, &source_column, depth + 1)
        },
    )
}

fn replayed_columns(relation: &SchemaRelation) -> &[SchemaColumn] {
    if relation
        .view
        .as_ref()
        .is_some_and(|view| !view.has_proven_definition() || !relation.coverage.columns.is_proven())
    {
        return &[];
    }
    &relation.columns
}

fn view_output_source(
    state: &SchemaState,
    relation: &SchemaRelation,
    output_column: &str,
) -> Option<(RelationKey, String)> {
    let view = relation.view.as_ref()?;
    let statements = Parser::parse_sql(&PostgreSqlDialect {}, &view.definition).ok()?;
    let [Statement::Query(query)] = statements.as_slice() else {
        return None;
    };
    if query.with.is_some() {
        return None;
    }
    let SetExpr::Select(select) = query.body.as_ref() else {
        return None;
    };
    let [source] = select.from.as_slice() else {
        return None;
    };
    if !source.joins.is_empty() {
        return None;
    }
    let TableFactor::Table {
        name,
        alias,
        args: None,
        ..
    } = &source.relation
    else {
        return None;
    };
    let source_relation = relation_key(name, &relation.schema, state, &BTreeSet::new())?;
    let binding = relation_binding(&source_relation, alias.as_ref(), state);
    let qualifier = alias
        .as_ref()
        .map(|alias| ident_key(&alias.name))
        .or_else(|| {
            name.0
                .last()
                .and_then(|part| part.as_ident())
                .map(ident_key)
        })?;
    for item in &select.projection {
        let (output, expression) = match item {
            SelectItem::UnnamedExpr(expression) => (None, expression),
            SelectItem::ExprWithAlias { expr, alias } => (Some(ident_key(alias)), expr),
            _ => continue,
        };
        let Some(exposed) = direct_column(expression, &qualifier, &source_relation) else {
            continue;
        };
        if output.as_deref().unwrap_or(&exposed) != output_column {
            continue;
        }
        let original = binding.original_column(&exposed)?;
        return Some((source_relation.clone(), original.to_string()));
    }
    None
}

fn direct_column(expr: &Expr, qualifier: &str, source: &RelationKey) -> Option<String> {
    match unwrap_expr(expr) {
        Expr::Identifier(column) => Some(ident_key(column)),
        Expr::CompoundIdentifier(parts) => match parts.as_slice() {
            [table, column] if ident_key(table) == qualifier => Some(ident_key(column)),
            [schema, table, column] if (ident_key(schema), ident_key(table)) == *source => {
                Some(ident_key(column))
            }
            _ => None,
        },
        _ => None,
    }
}
