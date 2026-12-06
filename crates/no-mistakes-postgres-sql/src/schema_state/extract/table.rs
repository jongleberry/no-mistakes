use super::columns::{extract_column, extract_table_constraint};
use super::{ident_parts, qualified_name};
use crate::idents::ident_key;
use crate::order_by_ascending;
use crate::schema::index_column_identifier;
use crate::schema_state::events::{
    SqlSchemaCreateIndex, SqlSchemaCreateTable, SqlSchemaIndexKeyDef,
};
use crate::schema_state::model::SchemaCoverageCategory;
use sqlparser::ast::{CreateIndex, CreateTable, Expr, IndexType};

pub(super) fn extract_create_table(
    table: &CreateTable,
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
    Some((
        SqlSchemaCreateTable {
            table: name,
            temporary: table.temporary,
            on_commit_drop: table.temporary
                && matches!(table.on_commit, Some(sqlparser::ast::OnCommit::Drop)),
            if_not_exists: table.if_not_exists,
            partitioned: table.partition_by.is_some(),
            partition_key: table.partition_by.as_ref().map(ToString::to_string),
            partition_of: table.partition_of.as_ref().and_then(qualified_name),
            inherits: table
                .inherits
                .iter()
                .flatten()
                .filter_map(qualified_name)
                .collect(),
            columns_complete: opaque_column_reason.is_none(),
            opaque_categories,
            opaque_column_reason,
            columns,
            constraints,
        },
        unsupported_constraints,
    ))
}

pub(super) fn extract_select_into(
    into: &sqlparser::ast::SelectInto,
) -> Option<SqlSchemaCreateTable> {
    let target = match into.targets.as_slice() {
        [Expr::Identifier(ident)] => std::slice::from_ref(ident),
        [Expr::CompoundIdentifier(idents)] => idents.as_slice(),
        _ => return None,
    };
    let name = sqlparser::ast::ObjectName(
        target
            .iter()
            .cloned()
            .map(sqlparser::ast::ObjectNamePart::Identifier)
            .collect(),
    );
    Some(SqlSchemaCreateTable {
        table: qualified_name(&name)?,
        temporary: into.temporary,
        on_commit_drop: false,
        if_not_exists: false,
        partitioned: false,
        partition_key: None,
        partition_of: None,
        inherits: Vec::new(),
        columns_complete: false,
        opaque_categories: vec![SchemaCoverageCategory::Columns],
        opaque_column_reason: Some(
            "SELECT ... INTO columns are not statically enumerated".to_string(),
        ),
        columns: Vec::new(),
        constraints: Vec::new(),
    })
}

fn opaque_create_info(table: &CreateTable) -> (Vec<SchemaCoverageCategory>, Option<String>) {
    use SchemaCoverageCategory as Cat;
    if table.query.is_some() {
        (
            vec![Cat::Columns],
            Some("CREATE TABLE AS SELECT columns are not statically enumerated".to_string()),
        )
    } else if table.like.is_some() {
        (
            vec![Cat::Columns, Cat::Constraints, Cat::Indexes],
            Some("CREATE TABLE LIKE copies definitions from another relation".to_string()),
        )
    } else if table.clone.is_some() {
        (
            vec![Cat::Columns, Cat::Constraints, Cat::Indexes],
            Some("CREATE TABLE CLONE copies definitions from another relation".to_string()),
        )
    } else if table.inherits.is_some() {
        (
            vec![Cat::Columns, Cat::Constraints],
            Some("CREATE TABLE INHERITS copies parent columns and constraints".to_string()),
        )
    } else if table.partition_of.is_some() {
        (
            vec![Cat::Columns, Cat::Constraints, Cat::Indexes],
            Some(
                "CREATE TABLE PARTITION OF inherits parent columns, constraints, and indexes"
                    .to_string(),
            ),
        )
    } else {
        (Vec::new(), None)
    }
}

pub(super) fn extract_create_index(index: &CreateIndex) -> Option<SqlSchemaCreateIndex> {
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
        definition: index.to_string(),
        if_not_exists: index.if_not_exists,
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
    if let Some(event) = extract_create_index(index) {
        let kind = if crate::parse::create_index_has_only(index, tokens) {
            SqlSchemaEventKind::Opaque {
                target: Some(event.table),
                categories: vec![SchemaCoverageCategory::Indexes],
                reason: "CREATE INDEX ON ONLY can leave a partitioned index invalid".into(),
            }
        } else {
            SqlSchemaEventKind::CreateIndex(event)
        };
        out.push(SqlSchemaEvent {
            line,
            source_order,
            kind,
        });
    }
}
