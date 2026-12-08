use super::qualified_name;
use crate::idents::ident_key;
use crate::schema::index_column_identifier;
use crate::schema_state::events::{SqlSchemaColumnDef, SqlSchemaConstraintDef};
use crate::schema_state::model::{SchemaGeneratedKind, SchemaIdentityKind};
use crate::schema_state::pg_type::{format_pg_type, is_serial_type, lookup_name};
mod foreign_keys;
mod provenance;
use foreign_keys::extract_fk;
use provenance::{
    check_constraint_line, inline_option_keyword_line, key_constraint_line, nonzero_line,
};
pub(in crate::schema_state::extract) use provenance::{identity_kind, is_deferrable};
use sqlparser::ast::{ColumnDef, ColumnOption, GeneratedExpressionMode, TableConstraint};
use sqlparser::keywords::Keyword;
use sqlparser::tokenizer::TokenWithSpan;

pub(super) fn extract_column(
    column: &ColumnDef,
    tokens: &[TokenWithSpan],
    fallback_line: usize,
) -> (SqlSchemaColumnDef, Vec<SqlSchemaConstraintDef>) {
    let name = ident_key(&column.name);
    let col_line = nonzero_line(column.name.span.start.line, fallback_line);
    let is_serial = is_serial_type(&column.data_type);
    let mut def = SqlSchemaColumnDef {
        name: name.clone(),
        data_type: format_pg_type(&column.data_type),
        type_name: lookup_name(&column.data_type),
        nullable: !is_serial,
        not_null_no_inherit: false,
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
            ColumnOption::NotNull => def.nullable = false,
            ColumnOption::Null => def.nullable = true,
            ColumnOption::Default(expr) => def.default_expression = Some(Box::new(expr.clone())),
            ColumnOption::PrimaryKey(pk) => {
                def.nullable = false;
                let pk_line = inline_option_keyword_line(
                    tokens,
                    column,
                    option.name.as_ref(),
                    Keyword::PRIMARY,
                    col_line,
                );
                constraints.push(SqlSchemaConstraintDef::PrimaryKey {
                    name: opt_name,
                    columns: vec![name.clone()],
                    deferrable: is_deferrable(pk.characteristics.as_ref()),
                    include_columns: pk.include.iter().map(ident_key).collect(),
                    line: pk_line,
                });
            }
            ColumnOption::Unique(unique) => {
                let unique_line = inline_option_keyword_line(
                    tokens,
                    column,
                    option.name.as_ref(),
                    Keyword::UNIQUE,
                    col_line,
                );
                constraints.push(SqlSchemaConstraintDef::Unique {
                    name: opt_name,
                    columns: vec![name.clone()],
                    nulls_not_distinct: unique.nulls_distinct
                        == sqlparser::ast::NullsDistinctOption::NotDistinct,
                    deferrable: is_deferrable(unique.characteristics.as_ref()),
                    include_columns: unique.include.iter().map(ident_key).collect(),
                    line: unique_line,
                });
            }
            ColumnOption::ForeignKey(fk) => {
                if let Some(fk_def) = extract_fk(opt_name, Some(&name), fk, tokens, true, col_line)
                {
                    constraints.push(fk_def);
                }
            }
            ColumnOption::Check(check) => {
                let check_line = check_constraint_line(
                    tokens,
                    &check.expr,
                    option.name.as_ref().or(check.name.as_ref()),
                    col_line,
                );
                constraints.push(SqlSchemaConstraintDef::Check {
                    name: opt_name.or_else(|| check.name.as_ref().map(ident_key)),
                    column: super::check_naming_column(&check.expr),
                    expression: check.expr.clone(),
                    no_inherit: check.no_inherit,
                    validated: check.enforced != Some(false),
                    line: check_line,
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
    tokens: &[TokenWithSpan],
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
            line: key_constraint_line(
                tokens,
                &pk.columns,
                pk.name.as_ref(),
                Keyword::PRIMARY,
                line,
            ),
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
            line: key_constraint_line(
                tokens,
                &unique.columns,
                unique.name.as_ref(),
                Keyword::UNIQUE,
                line,
            ),
        }),
        TableConstraint::ForeignKey(fk) => extract_fk(None, None, fk, tokens, validated, line),
        TableConstraint::Check(check) => Some(SqlSchemaConstraintDef::Check {
            name: check.name.as_ref().map(ident_key),
            column: super::check_naming_column(&check.expr),
            expression: check.expr.clone(),
            no_inherit: check.no_inherit,
            validated: validated && check.enforced != Some(false),
            line: check_constraint_line(tokens, &check.expr, check.name.as_ref(), line),
        }),
        _ => None,
    }
}
