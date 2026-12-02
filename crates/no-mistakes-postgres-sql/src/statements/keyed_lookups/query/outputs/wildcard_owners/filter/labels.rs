use super::{
    ident_key, local_relation_key, unwrap_expr, Expr, FilterReferences, FxHashSet, Select,
};
use crate::statements::keyed_lookups::table::output_label;
use sqlparser::ast::{SelectItem, SelectItemQualifiedWildcardKind};

impl FilterReferences<'_> {
    pub(super) fn mark_labels<'a>(
        &mut self,
        select: &Select,
        expressions: impl Iterator<Item = &'a Expr>,
    ) {
        let mut labels: FxHashSet<_> = select.projection.iter().filter_map(output_label).collect();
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
            .filter(|item| {
                matches!(
                    item,
                    SelectItem::Wildcard(_) | SelectItem::QualifiedWildcard(_, _)
                )
            })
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
                SelectItem::Wildcard(_) => {
                    labels.extend(local.inputs.columns.iter().cloned());
                    local.inputs.unknown_columns
                }
                SelectItem::QualifiedWildcard(
                    SelectItemQualifiedWildcardKind::ObjectName(name),
                    _,
                ) => {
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
                _ => true,
            };
        }
        unknown
    }
}
