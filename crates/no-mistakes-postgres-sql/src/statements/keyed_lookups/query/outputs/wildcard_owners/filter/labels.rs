use super::{
    ident_key, local_relation_key, unwrap_expr, Expr, FilterReferences, FxHashSet, Query, Select,
};
use crate::statements::keyed_lookups::table::output_label;
use sqlparser::ast::{ObjectName, SelectItem, SelectItemQualifiedWildcardKind};

impl FilterReferences<'_> {
    pub(super) fn mark_labels<'a>(
        &mut self,
        query: Option<&Query>,
        select: &Select,
        expressions: impl Iterator<Item = &'a Expr>,
    ) {
        let from_enclosing = |name: &str| {
            let layout = self.wildcard_layout(&crate::idents::relation_part_key(name))?;
            if layout.complete && layout.columns.len() == 1 {
                layout.columns.first().cloned()
            } else {
                None
            }
        };
        let mut labels: FxHashSet<_> = select
            .projection
            .iter()
            .filter_map(|item| match item {
                SelectItem::UnnamedExpr(expr) => match query {
                    Some(query) => crate::output_label::implicit_label_in_query_scope(
                        expr,
                        query,
                        &select.from,
                        Some(&from_enclosing),
                    ),
                    None => crate::output_label::implicit_label_in_visible_from(
                        expr,
                        &select.from,
                        Some(&from_enclosing),
                    ),
                },
                _ => output_label(item, &select.from),
            })
            .collect();
        let unknown = self.wildcard_output_labels(select, &mut labels);
        self.output_labels.extend(
            expressions
                .map(unwrap_expr)
                .filter(|expr| matches!(expr, Expr::Identifier(name) if unknown || labels.contains(&ident_key(name))))
                .map(std::ptr::from_ref),
        );
    }

    fn wildcard_output_labels(&self, select: &Select, labels: &mut FxHashSet<String>) -> bool {
        let mut wildcards = select
            .projection
            .iter()
            .filter_map(projection_wildcard)
            .peekable();
        if wildcards.peek().is_none() {
            return false;
        }
        let mut local = super::super::LocalScope::default();
        for chain in &select.from {
            local.register_chain(chain, None);
        }
        let mut unknown = false;
        for item in wildcards {
            unknown |= match item {
                Wildcard::All => {
                    labels.extend(local.inputs.columns.iter().cloned());
                    local.inputs.unknown_columns
                }
                Wildcard::Qualified(name) => {
                    let qualifier = local_relation_key(name);
                    let layout = local
                        .inputs
                        .qualifiers
                        .get(&qualifier)
                        .or_else(|| self.wildcard_layout(&qualifier));
                    if let Some(layout) = layout {
                        labels.extend(layout.columns.iter().cloned());
                    }
                    layout.is_none_or(|layout| !layout.complete)
                }
                Wildcard::Opaque => true,
            };
        }
        unknown
    }
}

enum Wildcard<'a> {
    All,
    Qualified(&'a ObjectName),
    Opaque,
}

fn projection_wildcard(item: &SelectItem) -> Option<Wildcard<'_>> {
    match item {
        SelectItem::Wildcard(_) => Some(Wildcard::All),
        SelectItem::QualifiedWildcard(kind, _) => Some(match kind {
            SelectItemQualifiedWildcardKind::ObjectName(name) => Wildcard::Qualified(name),
            SelectItemQualifiedWildcardKind::Expr(_) => Wildcard::Opaque,
        }),
        SelectItem::UnnamedExpr(expr)
        | SelectItem::ExprWithAlias { expr, .. }
        | SelectItem::ExprWithAliases { expr, .. } => match unwrap_expr(expr) {
            Expr::Wildcard(_) => Some(Wildcard::All),
            Expr::QualifiedWildcard(name, _) => Some(Wildcard::Qualified(name)),
            _ => None,
        },
    }
}
