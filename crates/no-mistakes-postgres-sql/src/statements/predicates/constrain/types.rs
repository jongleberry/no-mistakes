use sqlparser::ast::Expr;
use std::collections::{BTreeMap, BTreeSet};

pub(super) const MAX_DEFERRED_CLAUSES: usize = 8;
pub(super) type DeferredComparison = (String, bool, Vec<String>);
pub(super) type JoinScopedColumn = (String, Vec<usize>, Vec<String>);
pub(super) type JoinScopedClause = (Vec<usize>, BTreeSet<String>);

pub(in super::super) struct ProjectedColumns {
    pub null_columns: Vec<(crate::SqlNullColumn, bool)>,
    pub constrained: Vec<String>,
    pub unqualified: Vec<String>,
    pub pending_comparisons: Vec<DeferredComparison>,
    pub join_scoped_columns: Vec<JoinScopedColumn>,
    pub inner_scope: Option<Box<crate::SqlInnerScopePredicateFact>>,
    pub uncertain_unqualified: Vec<String>,
}

pub(in super::super) struct ExtraOn<'a> {
    pub expr: &'a Expr,
    pub requires_plain_layout: bool,
    pub alias_hidden: bool,
    pub join_alias: Option<String>,
    pub join_members: Vec<usize>,
    pub join_all_base: bool,
    pub join_has_column_aliases: bool,
}

pub(in super::super) struct Instance<'a> {
    pub table: String,
    pub alias: Option<String>,
    pub column_aliases: Vec<String>,
    pub line: usize,
    pub local_on: Vec<&'a Expr>,
    pub row_pairs: Vec<(&'a Expr, &'a Expr, &'a Expr)>,
    pub extra_on: Vec<ExtraOn<'a>>,
    pub outer_alias_hidden: bool,
    pub outer_join_alias: Option<String>,
    pub outer_join_members: Vec<usize>,
    pub outer_join_all_base: bool,
    pub outer_join_has_column_aliases: bool,
    pub null_join_columns: Option<(Vec<usize>, Vec<String>)>,
    pub outer_join_column_aliases: Option<(Vec<usize>, Vec<String>)>,
    pub using_merged_peers: BTreeMap<String, BTreeSet<usize>>,
}

#[derive(Default)]
pub(super) struct Cols {
    pub never_true: bool,
    pub null_columns: BTreeMap<crate::SqlNullColumn, bool>,
    pub proven: BTreeSet<String>,
    pub pending: BTreeSet<String>,
    pub deferred: BTreeMap<String, BTreeSet<(bool, BTreeSet<String>)>>,
    pub join_scoped: BTreeMap<String, BTreeSet<JoinScopedClause>>,
    pub uncertain_unqualified: BTreeSet<String>,
}

pub(super) struct Ctx<'a, P> {
    pub instances: &'a [Instance<'a>],
    pub index: usize,
    pub from_items: usize,
    pub all_base: bool,
    pub outputs: &'a super::super::outputs::FromOutputs,
    pub top_selection: bool,
    pub positions: Option<&'a [(u32, u32)]>,
    pub projection: &'a P,
    pub outer_scope: bool,
    pub alias_hidden: bool,
    pub join_alias: Option<&'a str>,
    pub join_members: &'a [usize],
    pub join_all_base: bool,
    pub join_has_column_aliases: bool,
}

pub(super) fn collect_pending(
    deferred: std::collections::BTreeMap<
        String,
        std::collections::BTreeSet<(bool, std::collections::BTreeSet<String>)>,
    >,
) -> Vec<(String, bool, Vec<String>)> {
    deferred
        .into_iter()
        .flat_map(|(column, clauses)| {
            clauses.into_iter().map(move |(qualified, idents)| {
                (column.clone(), qualified, idents.into_iter().collect())
            })
        })
        .collect()
}

impl<'a> Instance<'a> {
    // The comparison resolver uses the final layout. Never reinterpret an
    // earlier qualifier through later positional aliases or merged columns.
    pub(super) fn visible_clauses(&self) -> impl Iterator<Item = &ExtraOn<'a>> {
        let plain = self.outer_join_column_aliases.is_none() && self.using_merged_peers.is_empty();
        self.extra_on
            .iter()
            .filter(move |on| plain || !on.requires_plain_layout)
    }
}

pub(super) fn build_inner_scope(cols: Cols) -> Option<Box<crate::SqlInnerScopePredicateFact>> {
    if cols.proven.is_empty()
        && cols.pending.is_empty()
        && cols.deferred.is_empty()
        && cols.uncertain_unqualified.is_empty()
    {
        return None;
    }
    Some(Box::new(crate::SqlInnerScopePredicateFact {
        constrained_columns: cols.proven.into_iter().collect(),
        unqualified_columns: cols.pending.into_iter().collect(),
        pending_comparisons: collect_pending(cols.deferred),
        uncertain_unqualified_columns: cols.uncertain_unqualified.into_iter().collect(),
    }))
}

pub(in super::super) struct Selection<'a> {
    pub predicate: Option<&'a Expr>,
    pub ranked_nulls: Vec<&'a Expr>,
}

impl<'a> Selection<'a> {
    pub(in super::super) fn new(
        select: &'a sqlparser::ast::Select,
        ranked: &[(&sqlparser::ast::Select, &'a Expr)],
    ) -> Self {
        Self {
            predicate: select.selection.as_ref(),
            ranked_nulls: ranked
                .iter()
                .filter_map(|&(owner, column)| std::ptr::eq(owner, select).then_some(column))
                .collect(),
        }
    }
}

impl<'a> From<Option<&'a Expr>> for Selection<'a> {
    fn from(predicate: Option<&'a Expr>) -> Self {
        Self {
            predicate,
            ranked_nulls: Vec::new(),
        }
    }
}
