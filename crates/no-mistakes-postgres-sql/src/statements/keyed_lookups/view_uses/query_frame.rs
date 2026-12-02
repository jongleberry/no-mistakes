use super::{QueryFrame, Scope};
use crate::fx::{FxHashMap, FxHashSet};
use crate::idents::{ident_key, relation_suffix_key, unwrap_expr};
use crate::statement_facts::SqlBareViewRowScope;
use crate::statements::keyed_lookups::query::outputs::wildcard_owners::local_relation_key;
use crate::statements::keyed_lookups::table::output_label;
use sqlparser::ast::{Expr, OrderByKind, Query, SelectItem, SetExpr};

impl QueryFrame {
    pub(super) fn new(query: &Query, scalar: bool, scopes: &[Scope]) -> Self {
        let mut cte_names = FxHashSet::default();
        let mut pending_ctes = FxHashMap::default();
        if let Some(with) = &query.with {
            for cte in &with.cte_tables {
                let name = ident_key(&cte.alias.name);
                if with.recursive {
                    cte_names.insert(name);
                } else {
                    pending_ctes.insert(std::ptr::from_ref(cte.query.as_ref()), name);
                }
            }
        }
        let sort_names: FxHashSet<_> = query
            .order_by
            .iter()
            .filter_map(|order| match &order.kind {
                OrderByKind::Expressions(expressions) => Some(expressions),
                _ => None,
            })
            .flatten()
            .map(|item| unwrap_expr(&item.expr))
            .filter(|expr| matches!(expr, Expr::Identifier(_)))
            .map(std::ptr::from_ref)
            .collect();
        let mut body = query.body.as_ref();
        if !sort_names.is_empty() {
            while let SetExpr::Query(inner) = body {
                body = inner.body.as_ref();
            }
        }
        let wrapped_outputs = if let SetExpr::Values(values) = body {
            let width: usize = values.rows.first().map_or(0, |row| {
                row.iter()
                    .map(|expr| values_output_width(expr, scopes))
                    .sum()
            });
            (1..=width).map(|index| format!("column{index}")).collect()
        } else if matches!(query.body.as_ref(), SetExpr::Query(_)) {
            body.as_select()
                .into_iter()
                .flat_map(|select| &select.projection)
                .filter_map(output_label)
                .collect()
        } else {
            FxHashSet::default()
        };
        Self {
            cte_names,
            pending_ctes,
            sort_names,
            set_output_only: matches!(body, SetExpr::SetOperation { .. }),
            wrapped_outputs,
            direct_select: query.body.as_select().map(std::ptr::from_ref),
            wrapped_body: match query.body.as_ref() {
                SetExpr::Query(child) => Some(std::ptr::from_ref(child.as_ref())),
                _ => None,
            },
            scalar,
            scope_depth: scopes.len(),
            retained_scope: false,
        }
    }
}

fn values_output_width(expr: &Expr, scopes: &[Scope]) -> usize {
    match expr {
        Expr::QualifiedWildcard(name, _) => {
            let key = local_relation_key(name);
            scopes
                .iter()
                .rev()
                .find(|scope| scope.bindings.contains_key(&key))
                .map_or(0, |scope| {
                    scope.derived_columns.get(&key).map_or_else(
                        || {
                            scope
                                .using_aliases
                                .get(&key)
                                .map_or(0, |columns| columns.len())
                        },
                        Vec::len,
                    )
                })
        }
        Expr::Wildcard(_) => 0,
        _ => 1,
    }
}

pub(super) fn collect_output_labels(
    current: &mut Scope,
    projection: &[SelectItem],
    outer: &[Scope],
) {
    use sqlparser::ast::SelectItemQualifiedWildcardKind::ObjectName;
    let mut aliases = FxHashSet::default();
    let mut relations = SqlBareViewRowScope::default();
    let scopes = std::iter::once(&*current).chain(outer.iter().rev());
    for item in projection {
        if let Some(label) = output_label(item) {
            aliases.insert(label);
            continue;
        }
        let SelectItem::QualifiedWildcard(wildcard, options) = item else {
            continue;
        };
        if *options != Default::default() {
            continue;
        }
        let ObjectName(name) = wildcard else {
            relations.opaque_peer = true;
            continue;
        };
        let key = local_relation_key(name);
        if let Some(scope) = scopes
            .clone()
            .find(|scope| scope.bindings.contains_key(&key))
        {
            scope.collect_wildcard(&key, &mut aliases, &mut relations);
        } else {
            relations.opaque_peer = true;
        }
    }
    current.output_aliases = aliases;
    current.wildcard_relations = relations;
}

impl Scope {
    fn collect_wildcard(
        &self,
        key: &str,
        aliases: &mut FxHashSet<String>,
        relations: &mut SqlBareViewRowScope,
    ) {
        if let Some(columns) = self.derived_columns.get(key) {
            aliases.extend(columns.iter().cloned());
        } else if let Some(output) = self.join_outputs.get(key) {
            aliases.extend(output.known_columns.iter().cloned());
            aliases.extend(
                output
                    .merged_using
                    .iter()
                    .filter(|(_, sources)| !super::bindings::catalog_only(sources))
                    .map(|(column, _)| column.clone()),
            );
            relations.opaque_peer |= output.opaque_input;
            for input in &output.physical_inputs {
                input.record_peer(relations);
            }
        } else if let Some(input) = self.physical_inputs.iter().find(|input| {
            input.qualifier == key
                || input.relation == key && input.qualifier == relation_suffix_key(key)
        }) {
            input.record_peer(relations);
        } else if let Some(alias) = self.using_aliases.get(key) {
            aliases.extend(alias.keys().cloned());
        } else {
            relations.opaque_peer = true;
        }
    }
}

pub(super) fn mark_scalar_body(body: &SetExpr, scalar_queries: &mut FxHashSet<*const Query>) {
    let mut bodies = vec![body];
    while let Some(body) = bodies.pop() {
        match body {
            SetExpr::Query(query) => {
                scalar_queries.insert(std::ptr::from_ref(query.as_ref()));
            }
            SetExpr::SetOperation { left, right, .. } => {
                bodies.push(left);
                bodies.push(right);
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests;
