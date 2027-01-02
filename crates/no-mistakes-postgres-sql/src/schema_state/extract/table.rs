use super::columns::{extract_column, extract_table_constraint};
use super::qualified_name;
use crate::schema_state::events::{
    SqlSchemaColumnDef, SqlSchemaConstraintDef, SqlSchemaCreateTable, SqlSchemaTableLike,
};
use crate::schema_state::model::{SchemaCoverageCategory, SchemaRelationKind};
use sqlparser::ast::{
    CreateTable, CreateTableLikeDefaults, CreateTableLikeKind, Expr, ForValues, Spanned,
};
use sqlparser::tokenizer::{Token, TokenWithSpan};

mod indexes;
pub(super) use indexes::record_create_index;

pub(super) fn extract_create_table(
    table: &CreateTable,
    tokens: &[TokenWithSpan],
    line: usize,
) -> Option<(SqlSchemaCreateTable, bool)> {
    let name = qualified_name(&table.name)?;
    // sqlparser drops the OF type. Check the first token after the parsed
    // name so PARTITION OF and quoted names cannot be mistaken for it.
    let end = table.name.span().end;
    let next = tokens
        .iter()
        .find(|t| t.span.start >= end && !matches!(t.token, Token::Whitespace(_)));
    let of_type = matches!(next.map(|t| &t.token), Some(Token::Word(w)) if w.keyword == sqlparser::keywords::Keyword::OF);
    let (columns, constraints, unsupported_constraints) =
        definitions(&table.columns, &table.constraints, line);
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
            on_commit_drop: table.temporary
                && matches!(table.on_commit, Some(sqlparser::ast::OnCommit::Drop)),
            opaque_query: false,
            if_not_exists: table.if_not_exists,
            conditional: false,
            catalog_guard: None,
            kind: if table.partition_by.is_some() {
                SchemaRelationKind::PartitionedTable
            } else {
                SchemaRelationKind::Table
            },
            foreign_server: None,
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
            of_type,
            columns_complete,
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
        opaque_query: false,
        if_not_exists: false,
        conditional: false,
        catalog_guard: None,
        kind: SchemaRelationKind::Table,
        foreign_server: None,
        partition_key: None,
        partition_of: None,
        partition_default: false,
        inherits: Vec::new(),
        likes: Vec::new(),
        of_type: false,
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
    let Some(template) = &table.like else {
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
    let (CreateTableLikeKind::Parenthesized(template) | CreateTableLikeKind::Plain(template)) =
        template;
    qualified_name(&template.name)
        .map(|source| SqlSchemaTableLike {
            source,
            before_column: 0,
            line,
            comments: false,
            constraints: false,
            defaults: template.defaults == Some(CreateTableLikeDefaults::Including),
            generated: false,
            identity: false,
            indexes: false,
        })
        .into_iter()
        .collect()
}

pub(super) fn definitions(
    column_defs: &[sqlparser::ast::ColumnDef],
    table_constraints: &[sqlparser::ast::TableConstraint],
    line: usize,
) -> (Vec<SqlSchemaColumnDef>, Vec<SqlSchemaConstraintDef>, bool) {
    let mut columns = Vec::with_capacity(column_defs.len());
    let mut constraints = Vec::new();
    for col in column_defs {
        let (col_def, col_constraints) = extract_column(col, line);
        columns.push(col_def);
        constraints.extend(col_constraints);
    }
    let mut unsupported_constraints = false;
    for constraint in table_constraints {
        if let Some(def) = extract_table_constraint(constraint, true, line) {
            constraints.push(def);
        } else {
            unsupported_constraints = true;
        }
    }
    (columns, constraints, unsupported_constraints)
}
