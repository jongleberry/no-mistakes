use super::columns::{extract_column, extract_table_constraint};
use super::{ident_parts, qualified_name};
use crate::idents::ident_key;
use crate::order_by_ascending;
use crate::schema::index_column_identifier;
use crate::schema_state::events::{
    SqlSchemaCreateIndex, SqlSchemaCreateTable, SqlSchemaIndexKeyDef, SqlSchemaTableLike,
};
use crate::schema_state::model::SchemaCoverageCategory;
use sqlparser::ast::{
    CreateIndex, CreateTable, CreateTableLikeDefaults, CreateTableLikeKind, Expr, ForValues,
    IndexType,
};
use sqlparser::tokenizer::TokenWithSpan;

pub(super) fn extract_create_table(
    table: &CreateTable,
    tokens: &[TokenWithSpan],
    line: usize,
) -> Option<(SqlSchemaCreateTable, bool)> {
    let name = qualified_name(&table.name)?;
    let mut columns = Vec::with_capacity(table.columns.len());
    let mut constraints = Vec::new();
    for col in &table.columns {
        let (col_def, col_constraints) = extract_column(col, line);
        columns.push(col_def);
        constraints.extend(col_constraints);
    }
    let mut unsupported_constraints = false;
    for constraint in &table.constraints {
        if let Some(def) = extract_table_constraint(constraint, true, line) {
            constraints.push(def);
        } else {
            unsupported_constraints = true;
        }
    }
    let (opaque_categories, opaque_column_reason) = opaque_create_info(table);
    let likes = table_likes(table, tokens, line);
    let columns_complete = opaque_column_reason.is_none()
        && likes.is_empty()
        && table.inherits.is_none()
        && table.partition_of.is_none();
    Some((
        SqlSchemaCreateTable {
            table: name,
            temporary: table.temporary,
            if_not_exists: table.if_not_exists,
            partitioned: table.partition_by.is_some(),
            partition_default: matches!(table.for_values, Some(ForValues::Default)),
            partition_key: table.partition_by.clone(),
            partition_of: table.partition_of.as_ref().and_then(qualified_name),
            inherits: table
                .inherits
                .iter()
                .flatten()
                .filter_map(qualified_name)
                .collect(),
            likes,
            columns_complete,
            opaque_categories,
            opaque_column_reason,
            columns,
            constraints,
        },
        unsupported_constraints,
    ))
}

fn opaque_create_info(table: &CreateTable) -> (Vec<SchemaCoverageCategory>, Option<String>) {
    use SchemaCoverageCategory as Cat;
    if table.query.is_some() {
        (
            vec![Cat::Columns],
            Some("CREATE TABLE AS SELECT columns are not statically enumerated".to_string()),
        )
    } else if table.clone.is_some() {
        (
            vec![Cat::Columns, Cat::Constraints, Cat::Indexes],
            Some("CREATE TABLE CLONE copies definitions from another relation".to_string()),
        )
    } else {
        (Vec::new(), None)
    }
}

// Mixed element lists retain AST columns and the first LIKE; source tokens retain every LIKE's position and options.
fn table_likes(
    table: &CreateTable,
    tokens: &[TokenWithSpan],
    line: usize,
) -> Vec<SqlSchemaTableLike> {
    let Some(like) = &table.like else {
        return Vec::new();
    };
    let copies = crate::parse::table_like_copies(tokens);
    if !copies.is_empty() {
        return copies
            .into_iter()
            .filter_map(|(name, options, position)| {
                Some(SqlSchemaTableLike {
                    source: qualified_name(&name)?,
                    before_column: table
                        .columns
                        .partition_point(|column| column.name.span.start < position),
                    line: usize::try_from(position.line).unwrap_or(line).max(line),
                    comments: options.comments,
                    constraints: options.constraints,
                    defaults: options.defaults,
                    generated: options.generated,
                    identity: options.identity,
                    indexes: options.indexes,
                })
            })
            .collect();
    }
    let (CreateTableLikeKind::Parenthesized(like) | CreateTableLikeKind::Plain(like)) = like;
    qualified_name(&like.name)
        .map(|source| SqlSchemaTableLike {
            source,
            before_column: 0,
            line,
            comments: false,
            constraints: false,
            defaults: like.defaults == Some(CreateTableLikeDefaults::Including),
            generated: false,
            identity: false,
            indexes: false,
        })
        .into_iter()
        .collect()
}

fn extract_create_index(index: &CreateIndex, only: bool) -> Option<SqlSchemaCreateIndex> {
    let table = qualified_name(&index.table_name)?;
    let keys = index
        .columns
        .iter()
        .map(|col| {
            let descending = order_by_ascending(&col.column.options) == Some(false);
            SqlSchemaIndexKeyDef {
                column: index_column_identifier(col).map(ident_key),
                expression: col.column.expr.to_string(),
                inferred_name: match crate::idents::unwrap_expr(&col.column.expr) {
                    Expr::Function(function) => ident_parts(&function.name).pop(),
                    _ => None,
                },
                opclass: col
                    .operator_class
                    .as_ref()
                    .map(|op| ident_parts(op).join(".")),
                descending,
                nulls_first: col.column.options.nulls_first.unwrap_or(descending),
            }
        })
        .collect();
    let access_method = match index.using.as_ref() {
        None | Some(IndexType::BTree) => "btree".to_string(),
        Some(IndexType::Hash) => "hash".to_string(),
        Some(other) => other.to_string().to_ascii_lowercase(),
    };
    Some(SqlSchemaCreateIndex {
        name: index.name.as_ref().and_then(qualified_name),
        table,
        unique: index.unique,
        access_method,
        keys,
        include_columns: index.include.iter().map(ident_key).collect(),
        predicate: index.predicate.as_ref().map(ToString::to_string),
        ast: Box::new(index.clone()),
        if_not_exists: index.if_not_exists,
        only,
    })
}

pub(super) fn record_create_index(
    index: &CreateIndex,
    tokens: &[sqlparser::tokenizer::TokenWithSpan],
    line: usize,
    source_order: Vec<usize>,
    out: &mut Vec<crate::schema_state::SqlSchemaEvent>,
) {
    use crate::schema_state::{SqlSchemaEvent, SqlSchemaEventKind};
    if let Some(event) =
        extract_create_index(index, crate::parse::create_index_has_only(index, tokens))
    {
        out.push(SqlSchemaEvent {
            line,
            source_order,
            kind: SqlSchemaEventKind::CreateIndex(event),
        });
    }
}
