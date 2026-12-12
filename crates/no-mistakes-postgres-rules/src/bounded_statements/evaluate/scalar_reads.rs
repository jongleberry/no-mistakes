use super::outer_reads::reads_outer;
use no_mistakes_postgres_engine::{
    SchemaCatalog, SqlBoundItemKind, SqlBoundPin, SqlBoundQuery, SqlPinSource, SqlScalarReads,
};
use no_mistakes_postgres_sql::idents::{ident_key, unwrap_expr};
use sqlparser::{
    ast::{BinaryOperator, Expr},
    tokenizer::Location,
};
use std::{borrow::Cow, collections::BTreeSet};

pub(super) fn project<'a>(
    query: &'a SqlBoundQuery,
    scalar: Option<&SqlScalarReads>,
    catalog: &SchemaCatalog,
) -> Cow<'a, SqlBoundQuery> {
    let Some(scalar) = scalar else {
        return Cow::Borrowed(query);
    };
    let mut sites = BTreeSet::new();
    for read in &scalar.reads {
        let outer = scalar.outer_columns.contains(&read.column)
            || scalar.outer_tables.iter().any(|(name, aliases)| {
                catalog.bounded_relation(name).is_some_and(|table| {
                    super::super::arrays::column_type(table, aliases, &read.column).is_some()
                })
            });
        if outer && reads_outer(read, catalog) {
            sites.extend(
                read.sites
                    .iter()
                    .copied()
                    .filter(|site| *site != Location::empty()),
            );
        }
    }
    if sites.is_empty() {
        return Cow::Borrowed(query);
    }
    project_columns(query, &sites, catalog)
}

fn project_columns<'a>(
    query: &'a SqlBoundQuery,
    sites: &BTreeSet<Location>,
    catalog: &SchemaCatalog,
) -> Cow<'a, SqlBoundQuery> {
    let mut projected = Cow::Borrowed(query);
    for (index, item) in query.items.iter().enumerate() {
        match &item.kind {
            SqlBoundItemKind::Query(inner) => {
                if let Cow::Owned(inner) = project_columns(inner, sites, catalog) {
                    projected.to_mut().items[index].kind = SqlBoundItemKind::Query(inner);
                }
            }
            SqlBoundItemKind::Table(name) => {
                let Some(table) = catalog.bounded_relation(name) else {
                    continue;
                };
                for predicate in &item.predicate_conjuncts {
                    let Expr::BinaryOp {
                        left,
                        op: BinaryOperator::Eq,
                        right,
                    } = unwrap_expr(predicate)
                    else {
                        continue;
                    };
                    for (local, value) in [
                        (left.as_ref(), right.as_ref()),
                        (right.as_ref(), left.as_ref()),
                    ] {
                        let (Expr::Identifier(local), Expr::Identifier(value)) =
                            (unwrap_expr(local), unwrap_expr(value))
                        else {
                            continue;
                        };
                        let local = ident_key(local);
                        if !sites.contains(&value.span.start)
                            || super::super::arrays::column_type(
                                table,
                                &item.column_aliases,
                                &local,
                            )
                            .is_none()
                        {
                            continue;
                        }
                        let pin = SqlBoundPin {
                            alternative: None,
                            column: local,
                            unqualified_candidate: false,
                            expression: None,
                            source: SqlPinSource::Value,
                            null_safe: false,
                            reads: Vec::new(),
                            qualified_reads: Vec::new(),
                            peer_column: None,
                            single_value: false,
                        };
                        if !projected.items[index].pins.contains(&pin) {
                            projected.to_mut().items[index].pins.push(pin);
                        }
                    }
                }
            }
            _ => {}
        }
    }
    projected
}
