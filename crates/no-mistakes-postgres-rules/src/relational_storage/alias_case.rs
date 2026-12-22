use super::alias::{is_sole_primary_key, resolve_column, AliasCheck};
use super::alias_sql::{column_ident, is_null_literal, unwrap_nested};
use no_mistakes_postgres_engine::{CatalogTable, SchemaCatalog};
use sqlparser::ast::Expr;

pub(super) fn try_check(
    catalog: Option<&SchemaCatalog>,
    table: &CatalogTable,
    column: &str,
    expr: &Expr,
) -> Option<AliasCheck> {
    let (parent, pk) = parse_case_self_root(table, column, expr)?;
    Some(check_case_self_root(catalog, table, column, parent, pk))
}

fn parse_case_self_root<'a>(
    table: &'a CatalogTable,
    column: &str,
    expr: &Expr,
) -> Option<(&'a str, &'a str)> {
    let Expr::Case {
        operand: None,
        conditions,
        else_result,
        ..
    } = expr
    else {
        return None;
    };
    if conditions.len() != 1 {
        return None;
    }
    let when = &conditions[0];
    let (parent_expr, pk_expr, null_expr) = match unwrap_nested(&when.condition) {
        Expr::IsNull(parent) => (parent.as_ref(), &when.result, else_result.as_deref()),
        Expr::IsNotNull(parent) => (parent.as_ref(), else_result.as_deref()?, Some(&when.result)),
        _ => return None,
    };
    if let Some(null_expr) = null_expr {
        if !is_null_literal(null_expr) {
            return None;
        }
    }
    let parent = resolve_column(table, &column_ident(parent_expr)?)?;
    let pk = resolve_column(table, &column_ident(pk_expr)?)?;
    (parent != column && pk != column).then_some((parent, pk))
}

fn check_case_self_root(
    catalog: Option<&SchemaCatalog>,
    table: &CatalogTable,
    column: &str,
    parent: &str,
    pk: &str,
) -> AliasCheck {
    let mut has_validated_fk = false;
    let mut has_unvalidated_fk = false;
    for fk in &table.foreign_keys {
        let same_table = catalog.map_or_else(
            || fk.referenced_table == table.name,
            |cat| cat.same_relation(&fk.referenced_table, &table.name),
        );
        if same_table
            && fk.columns.len() == 1
            && fk.columns[0] == parent
            && fk.referenced_columns.len() == 1
            && fk.referenced_columns[0] == column
        {
            if fk.validated {
                has_validated_fk = true;
                break;
            }
            has_unvalidated_fk = true;
        }
    }
    let sole_pk = is_sole_primary_key(table, pk);
    if has_validated_fk && sole_pk {
        return AliasCheck::Matched;
    }
    let mut parts = Vec::new();
    if !has_validated_fk {
        if has_unvalidated_fk {
            parts.push(format!(
                "self-reference foreign key from {parent} to {column} is not validated"
            ));
        } else {
            parts.push(format!(
                "{parent} has no validated self-reference foreign key to {column}"
            ));
        }
    }
    if !sole_pk {
        parts.push(format!("{pk} is not the sole primary key"));
    }
    AliasCheck::Mismatch(Some(format!(
        "CASE self-root alias is missing required proofs: {}",
        parts.join(" and ")
    )))
}
