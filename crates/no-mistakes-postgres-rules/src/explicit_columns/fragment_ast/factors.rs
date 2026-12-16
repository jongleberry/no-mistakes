use super::dml::{visit_join_constraint, visit_table_args};
use super::ident_ref;
use super::types::{alias_columns, opaque_derived_rel};
use super::{collect_query_projection, FragmentStar, Rel, Scope};
use no_mistakes_postgres_sql::idents::{object_name_ident, object_name_identity};
use no_mistakes_postgres_sql::star_projection::{overlay_derived_columns, WholeRowUses};
use sqlparser::ast::{OrderByExpr, Select, TableFactor, TableWithJoins};

pub(super) fn extend_outer(local: &[Rel], outer: &[Rel]) -> Vec<Rel> {
    let mut combined = Vec::with_capacity(local.len() + outer.len());
    combined.extend(local.iter().cloned().map(|mut r| {
        r.depth = 0;
        r
    }));
    combined.extend(outer.iter().cloned().map(|mut r| {
        r.depth += 1;
        r
    }));
    combined
}

pub(super) fn collect_rels(
    from: &[TableWithJoins],
    scope: Scope<'_>,
    out: &mut Vec<FragmentStar>,
) -> Vec<Rel> {
    collect_from(from, scope, None, out)
}

pub(super) fn collect_select_rels(
    select: &Select,
    scope: Scope<'_>,
    narrowed: bool,
    order: &[OrderByExpr],
    out: &mut Vec<FragmentStar>,
) -> Vec<Rel> {
    let whole_rows = WholeRowUses::for_derived(select, narrowed, order).filter(|_| scope.narrow);
    collect_from(&select.from, scope, whole_rows.as_ref(), out)
}

fn collect_from(
    from: &[TableWithJoins],
    scope: Scope<'_>,
    whole_rows: Option<&WholeRowUses>,
    out: &mut Vec<FragmentStar>,
) -> Vec<Rel> {
    let mut rels = Vec::new();
    for table in from {
        push_factor(&table.relation, scope, &mut rels, whole_rows, out);
        for join in &table.joins {
            push_factor(&join.relation, scope, &mut rels, whole_rows, out);
            let outer = extend_outer(&rels, scope.outer_rels);
            let join_scope = Scope {
                outer_rels: &outer,
                ..scope
            };
            visit_join_constraint(&join.join_operator, join_scope, out);
        }
    }
    rels
}

pub(super) fn push_factor(
    factor: &TableFactor,
    scope: Scope<'_>,
    rels: &mut Vec<Rel>,
    whole_rows: Option<&WholeRowUses>,
    out: &mut Vec<FragmentStar>,
) {
    match factor {
        TableFactor::Table {
            name, alias, args, ..
        } => {
            if let Some(table_args) = args {
                if !rels.is_empty() {
                    let outer = extend_outer(rels, scope.outer_rels);
                    let lat_scope = Scope {
                        outer_rels: &outer,
                        ..scope
                    };
                    visit_table_args(table_args, lat_scope, out);
                } else {
                    visit_table_args(table_args, scope, out);
                }
                let binding = alias
                    .as_ref()
                    .map(|alias| &alias.name)
                    .or_else(|| object_name_ident(name));
                rels.push(Rel {
                    table: String::new(),
                    alias: binding.map(ident_ref),
                    join_aliases: Vec::new(),
                    explicit_columns: alias_columns(alias.as_ref()),
                    has_column_aliases: false,
                    is_local_derived: true,
                    is_opaque: true,
                    physical_target: false,
                    hidden_by_join_alias: false,
                    depth: 0,
                });
                return;
            }
            let table = object_name_identity(name);
            let is_cte = name.0.len() == 1 && scope.ctes.iter().any(|cte| cte == &table);
            let explicit_columns = alias_columns(alias.as_ref());
            let has_column_aliases = !is_cte && !explicit_columns.is_empty();
            rels.push(Rel {
                table,
                alias: alias.as_ref().map(|a| ident_ref(&a.name)),
                join_aliases: Vec::new(),
                explicit_columns,
                has_column_aliases,
                is_local_derived: is_cte,
                is_opaque: is_cte,
                physical_target: false,
                hidden_by_join_alias: false,
                depth: 0,
            });
        }
        TableFactor::Derived {
            lateral,
            subquery,
            alias,
            ..
        } => {
            let narrowed = whole_rows.is_some_and(|uses| uses.narrows_derived(factor));
            if *lateral && !rels.is_empty() {
                let outer = extend_outer(rels, scope.outer_rels);
                let lat_scope = Scope {
                    outer_rels: &outer,
                    ..scope
                };
                collect_query_projection(subquery, lat_scope, false, narrowed, &[], out);
            } else {
                collect_query_projection(subquery, scope, false, narrowed, &[], out);
            }
            let mut rel = opaque_derived_rel(alias.as_ref());
            if let Some(cols) = overlay_derived_columns(subquery, &rel.explicit_columns) {
                rel.explicit_columns = cols;
                rel.is_opaque = false;
            }
            rels.push(rel);
        }
        TableFactor::NestedJoin {
            table_with_joins,
            alias,
        } => {
            let mut inner = collect_from(
                std::slice::from_ref(table_with_joins),
                scope,
                whole_rows.filter(|_| alias.is_none()),
                out,
            );
            if let Some(alias) = alias {
                let name = ident_ref(&alias.name);
                let renames_output = !alias.columns.is_empty();
                for r in &mut inner {
                    r.join_aliases = vec![name.clone()];
                    r.hidden_by_join_alias = true;
                    r.is_opaque |= renames_output;
                }
            }
            rels.extend(inner);
        }
        TableFactor::Function { alias, .. }
        | TableFactor::TableFunction { alias, .. }
        | TableFactor::UNNEST { alias, .. }
        | TableFactor::JsonTable { alias, .. }
        | TableFactor::XmlTable { alias, .. }
        | TableFactor::OpenJsonTable { alias, .. } => {
            rels.push(opaque_derived_rel(alias.as_ref()));
        }
        _ => rels.push(opaque_derived_rel(None)),
    }
}

pub(super) fn order_subqueries(
    order: &[OrderByExpr],
    rels: &[Rel],
    scope: Scope<'_>,
    out: &mut Vec<FragmentStar>,
) {
    if order.is_empty() {
        return;
    }
    let outer_rels = extend_outer(rels, scope.outer_rels);
    let scope = Scope {
        outer_rels: &outer_rels,
        ..scope
    };
    for order in order {
        super::walk_subqueries(&order.expr, scope, out);
    }
}
