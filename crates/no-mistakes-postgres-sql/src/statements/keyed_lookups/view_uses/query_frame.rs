use super::{QueryFrame, Scope};
mod values;
use crate::fx::FxHashSet;
use crate::idents::{relation_suffix_key, unwrap_expr};
use crate::statement_facts::SqlBareViewRowScope;
use crate::statements::keyed_lookups::query::outputs::wildcard_owners::local_relation_key;
use crate::statements::keyed_lookups::table::output_label;
use sqlparser::ast::{Expr, OrderByKind, Query, Select, SelectItem, SetExpr};

impl QueryFrame {
    pub(super) fn new(
        query: &Query,
        scalar: bool,
        scopes: &[Scope],
        outer_ctes: Option<crate::output_label::OuterCteOutputs<'_>>,
    ) -> Self {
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
        let values_width = match body {
            SetExpr::Values(values) if !sort_names.is_empty() => {
                Some(std::sync::Arc::new(values::width(values, scopes)))
            }
            _ => None,
        };
        let wrapped_outputs = if matches!(query.body.as_ref(), SetExpr::Query(_)) {
            body.as_select()
                .into_iter()
                .flat_map(|select| {
                    select
                        .projection
                        .iter()
                        .filter_map(move |item| output_label(item, &select.from))
                })
                .collect()
        } else {
            FxHashSet::default()
        };
        Self {
            ctes: super::super::query::cte_scope::CteScope::new_with_outer(query, outer_ctes),
            sort_names,
            set_output_only: matches!(body, SetExpr::SetOperation { .. }),
            wrapped_outputs,
            values_width,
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

pub(super) fn collect_output_labels(current: &mut Scope, select: &Select, outer: &[Scope]) {
    use sqlparser::ast::SelectItemQualifiedWildcardKind::ObjectName;
    let mut aliases = FxHashSet::default();
    let mut relations = SqlBareViewRowScope::default();
    let scopes = std::iter::once(&*current).chain(outer.iter().rev());
    for item in &select.projection {
        if let Some(label) = output_label(item, &select.from) {
            aliases.insert(label);
            continue;
        }
        let key = match item {
            SelectItem::QualifiedWildcard(wildcard, options) => {
                if *options != Default::default() {
                    continue;
                }
                let ObjectName(name) = wildcard else {
                    relations.opaque_peer = true;
                    continue;
                };
                local_relation_key(name)
            }
            SelectItem::UnnamedExpr(expr) => match unwrap_expr(expr) {
                Expr::QualifiedWildcard(name, _) => local_relation_key(name),
                _ => continue,
            },
            _ => continue,
        };
        match wildcard_owner(scopes.clone(), &key) {
            Some(WildcardOwner::Binding(scope)) => {
                scope.collect_wildcard(&key, &mut aliases, &mut relations)
            }
            Some(WildcardOwner::DefaultSchema) => relations.peers.push(key),
            None => relations.opaque_peer = true,
        }
    }
    current.output_aliases = aliases;
    current.wildcard_relations = relations;
}

enum WildcardOwner<'a> {
    Binding(&'a Scope),
    DefaultSchema,
}

fn wildcard_owner<'a>(
    mut scopes: impl Iterator<Item = &'a Scope>,
    key: &str,
) -> Option<WildcardOwner<'a>> {
    let short = relation_suffix_key(key);
    scopes.find_map(|scope| {
        if scope.bindings.contains_key(key) {
            Some(WildcardOwner::Binding(scope))
        } else if short != key
            && scope
                .physical_inputs
                .iter()
                .any(|input| input.unqualified && input.relation == short)
        {
            Some(WildcardOwner::DefaultSchema)
        } else {
            None
        }
    })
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
            aliases.extend(output.explicit_aliases.iter().cloned());
            if output.renamed {
                relations.opaque_peer = true;
                return;
            }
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
        } else if let Some(input) = self
            .physical_inputs
            .iter()
            .find(|input| input.matches_qualifier(key))
        {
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
