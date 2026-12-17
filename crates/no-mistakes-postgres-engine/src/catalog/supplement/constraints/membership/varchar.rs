use super::super::{SchemaProvenance, SchemaRelation, SnapshotTable};
use super::casts::{
    is_varchar_type, string_literal, text_cast_literal, unnest, varchar_cast_literal,
};
use crate::catalog::parse_postgres_expression;
use crate::catalog::supplement::columns::equivalent_type;
use no_mistakes_postgres_sql::idents::ident_key;
use no_mistakes_postgres_sql::schema_state::VarcharBinding;
use sqlparser::ast::{BinaryOperator, CastKind, DataType, Expr, InTarget};

pub(in crate::catalog::supplement) fn matches(
    migration: &str,
    observed: &str,
    provenance: &SchemaProvenance,
    relation: &SchemaRelation,
    table: &SnapshotTable,
) -> bool {
    let Some(binding) = provenance.varchar_binding.as_deref() else {
        return false;
    };
    if !relation.coverage.columns.is_proven()
        || table.varchar_operators.get(&binding.symbol) != Some(&binding.owner)
        || !table.visible_varchar_comparison
        || (binding.before_create && has_competing_overload(table, binding))
        // Only the left operand is typed. The bare literal can take the
        // other operand's type, so require proof about varchar coercion.
        || (binding.requires_integer_cast_check && table.implicit_varchar_to_integer_cast != Some(false))
    {
        return false;
    }
    parse_postgres_expression(migration)
        .zip(parse_postgres_expression(observed))
        .is_some_and(|(original, printed)| {
            let Some((left, symbol, value)) = comparison(&original) else {
                return false;
            };
            let Expr::Identifier(column) = left else {
                return false;
            };
            symbol == binding.symbol
                && proven_column(relation, table, &ident_key(column))
                && reprint(&printed, left, &symbol, &value, binding.before_create)
        })
}

fn has_competing_overload(table: &SnapshotTable, binding: &VarcharBinding) -> bool {
    let legacy_competitor = table
        .varchar_comparison_competitors
        .as_ref()
        .is_none_or(|symbols| symbols.contains(&binding.symbol));
    let Some(overloads) = &table.varchar_comparison_overloads else {
        return legacy_competitor;
    };
    let mut found = false;
    for overload in overloads
        .iter()
        .filter(|overload| overload.symbol == binding.symbol)
    {
        found = true;
        let incompatible = overload.left.schema == "pg_catalog"
            && overload.left.name == "int4"
            && binding.stable_casts
            && table.implicit_varchar_to_integer_cast == Some(false);
        if !incompatible && !binding.later_overloads.contains(overload) {
            return true;
        }
    }
    // An older symbol inventory can identify evidence missing from the detailed inventory.
    !found
        && table
            .varchar_comparison_competitors
            .as_ref()
            .is_some_and(|_| legacy_competitor)
}

fn proven_column(relation: &SchemaRelation, table: &SnapshotTable, name: &str) -> bool {
    let observed = table.columns.as_ref().and_then(|columns| columns.get(name));
    relation
        .columns
        .iter()
        .find(|column| column.name == name)
        .zip(observed)
        .is_some_and(|(column, catalog)| {
            column.type_uncertainty.is_none()
                && is_varchar_type(&column.data_type)
                && equivalent_type(&column.data_type, &catalog.data_type)
        })
}

// PostgreSQL prints a single-value IN as equality. An explicit cast in
// the migration can change overload selection, so accept only bare literals.
fn comparison(expr: &Expr) -> Option<(&Expr, String, String)> {
    let (left, op, right) = match unnest(expr) {
        Expr::BinaryOp { left, op, right } => (left, op, right.as_ref()),
        Expr::In {
            expr,
            target: InTarget::List(values),
            negated: false,
            global: false,
        } if values.len() == 1 => (expr, &BinaryOperator::Eq, &values[0]),
        _ => return None,
    };
    Some((unnest(left), op.to_string(), string_literal(right)?))
}

fn reprint(expr: &Expr, column: &Expr, symbol: &str, value: &str, before_create: bool) -> bool {
    let Expr::BinaryOp { left, op, right } = unnest(expr) else {
        return false;
    };
    if op.to_string() != symbol {
        return false;
    }
    if before_create {
        matches!(unnest(left), Expr::Cast {
            kind: CastKind::Cast | CastKind::DoubleColon,
            expr, data_type: DataType::Text, format: None,
        } if unnest(expr) == column)
            && text_cast_literal(right).as_deref() == Some(value)
    } else {
        unnest(left) == column && varchar_cast_literal(right).as_deref() == Some(value)
    }
}
