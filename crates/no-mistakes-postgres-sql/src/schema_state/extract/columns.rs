use super::qualified_name;
use crate::idents::ident_key;
use crate::schema::index_column_identifier;
use crate::schema_state::events::{SqlSchemaColumnDef, SqlSchemaConstraintDef};
use crate::schema_state::model::{SchemaGeneratedKind, SchemaIdentityKind};
use crate::schema_state::pg_type::{
    catalog_array_display, format_pg_type, is_serial_type, lookup_name,
};
mod foreign_keys;
use foreign_keys::extract_fk;
use sqlparser::ast::{
    ColumnDef, ColumnOption, GeneratedAs, GeneratedExpressionMode, TableConstraint,
};

pub(super) fn extract_column(
    column: &ColumnDef,
    fallback_line: usize,
) -> (SqlSchemaColumnDef, Vec<SqlSchemaConstraintDef>) {
    let name = ident_key(&column.name);
    let col_line = nonzero_line(column.name.span.start.line, fallback_line);
    let is_serial = is_serial_type(&column.data_type);
    let type_name = lookup_name(&column.data_type);
    let mut def = SqlSchemaColumnDef {
        collation: None,
        name: name.clone(),
        data_type: format_pg_type(&column.data_type),
        catalog_array: catalog_array_display(&column.data_type, type_name.as_ref()),
        type_name,
        nullable: !is_serial,
        not_null_no_inherit: false,
        not_null_name: None,
        default_expression: None,
        generated: None,
        generated_expression: None,
        identity: None,
        is_serial,
        line: col_line,
    };
    let mut constraints = Vec::new();
    for option in &column.options {
        let opt_name = option.name.as_ref().map(ident_key);
        match &option.option {
            ColumnOption::Collation(name) => def.collation = Some(name.to_string()),
            ColumnOption::NotNull => {
                def.nullable = false;
                def.not_null_name = opt_name.or(def.not_null_name);
            }
            ColumnOption::Null => def.nullable = true,
            ColumnOption::Default(expr) => def.default_expression = Some(Box::new(expr.clone())),
            ColumnOption::PrimaryKey(pk) => {
                def.nullable = false;
                constraints.push(SqlSchemaConstraintDef::PrimaryKey {
                    name: opt_name,
                    columns: vec![name.clone()],
                    deferrable: is_deferrable(pk.characteristics.as_ref()),
                    include_columns: pk.include.iter().map(ident_key).collect(),
                    line: col_line,
                });
            }
            ColumnOption::Unique(unique) => {
                constraints.push(SqlSchemaConstraintDef::Unique {
                    name: opt_name,
                    columns: vec![name.clone()],
                    nulls_not_distinct: unique.nulls_distinct
                        == sqlparser::ast::NullsDistinctOption::NotDistinct,
                    deferrable: is_deferrable(unique.characteristics.as_ref()),
                    include_columns: unique.include.iter().map(ident_key).collect(),
                    line: col_line,
                });
            }
            ColumnOption::ForeignKey(fk) => {
                if let Some(fk_def) = extract_fk(opt_name, Some(&name), fk, true, col_line) {
                    constraints.push(fk_def);
                }
            }
            ColumnOption::Check(check) => {
                constraints.push(SqlSchemaConstraintDef::Check {
                    name: opt_name.or_else(|| check.name.as_ref().map(ident_key)),
                    column: super::check_naming_column(&check.expr),
                    expression: check.expr.clone(),
                    no_inherit: check.no_inherit,
                    validated: check.enforced != Some(false),
                    line: col_line,
                });
            }
            ColumnOption::Generated {
                generated_as,
                generation_expr,
                generation_expr_mode,
                ..
            } => {
                if let Some(expr) = generation_expr {
                    def.generated = Some(match generation_expr_mode {
                        Some(GeneratedExpressionMode::Stored) => SchemaGeneratedKind::Stored,
                        Some(GeneratedExpressionMode::Virtual) | None => {
                            SchemaGeneratedKind::Virtual
                        }
                    });
                    def.generated_expression = Some(Box::new(expr.clone()));
                } else {
                    def.nullable = false;
                    def.identity = Some(identity_kind(Some(*generated_as)));
                }
            }
            ColumnOption::Identity(_) => {
                def.nullable = false;
                def.identity = Some(SchemaIdentityKind::ByDefault);
            }
            _ => {}
        }
    }
    (def, constraints)
}

pub(super) fn extract_table_constraint(
    constraint: &TableConstraint,
    validated: bool,
    line: usize,
) -> Option<SqlSchemaConstraintDef> {
    match constraint {
        TableConstraint::PrimaryKey(pk) => Some(SqlSchemaConstraintDef::PrimaryKey {
            name: pk.name.as_ref().map(ident_key),
            columns: pk
                .columns
                .iter()
                .filter_map(index_column_identifier)
                .map(ident_key)
                .collect(),
            deferrable: is_deferrable(pk.characteristics.as_ref()),
            include_columns: pk.include.iter().map(ident_key).collect(),
            line,
        }),
        TableConstraint::Unique(unique) => Some(SqlSchemaConstraintDef::Unique {
            name: unique.name.as_ref().map(ident_key),
            columns: unique
                .columns
                .iter()
                .filter_map(index_column_identifier)
                .map(ident_key)
                .collect(),
            nulls_not_distinct: unique.nulls_distinct
                == sqlparser::ast::NullsDistinctOption::NotDistinct,
            deferrable: is_deferrable(unique.characteristics.as_ref()),
            include_columns: unique.include.iter().map(ident_key).collect(),
            line,
        }),
        TableConstraint::ForeignKey(fk) => extract_fk(None, None, fk, validated, line),
        TableConstraint::Check(check) => Some(SqlSchemaConstraintDef::Check {
            name: check.name.as_ref().map(ident_key),
            column: super::check_naming_column(&check.expr),
            expression: check.expr.clone(),
            no_inherit: check.no_inherit,
            validated: validated && check.enforced != Some(false),
            line,
        }),
        _ => None,
    }
}

pub(super) fn identity_kind(generated_as: Option<GeneratedAs>) -> SchemaIdentityKind {
    match generated_as {
        Some(GeneratedAs::Always) => SchemaIdentityKind::Always,
        _ => SchemaIdentityKind::ByDefault,
    }
}

fn nonzero_line(line: u64, fallback: usize) -> usize {
    usize::try_from(line)
        .ok()
        .filter(|n| *n > 0)
        .unwrap_or(fallback)
}

pub(in crate::schema_state::extract) fn is_deferrable(
    characteristics: Option<&sqlparser::ast::ConstraintCharacteristics>,
) -> bool {
    characteristics.is_some_and(|options| {
        options
            .deferrable
            .unwrap_or(options.initially == Some(sqlparser::ast::DeferrableInitial::Deferred))
    })
}
