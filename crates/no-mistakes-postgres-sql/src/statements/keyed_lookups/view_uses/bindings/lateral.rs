use super::Scope;
use crate::erased_visit::VisitErased;
use crate::fx::FxHashSet;
use crate::idents::{ident_key, relation_part_key, relation_suffix_key};
use crate::statements::keyed_lookups::query::outputs::wildcard_owners::{
    factor_wildcards, function_wildcards, local_relation_key, WildcardOwners,
};
use crate::statements::keyed_lookups::table::column_reference;
use sqlparser::ast::{
    Expr, Query, Select, SelectItem, SelectItemQualifiedWildcardKind, TableFactor, Visitor,
};
use std::ops::ControlFlow;
mod outputs;
pub(super) use outputs::preceding_column;
pub(super) use outputs::LateralDependencies;
use outputs::OutputUses;

pub(super) fn dependencies(
    factor: &TableFactor,
    prefix: &Scope,
    ancestors: &[Scope],
) -> LateralDependencies {
    let mut references = References {
        prefix,
        ancestors,
        nested: WildcardOwners::default(),
        candidates: FxHashSet::default(),
        outputs: OutputUses::for_factor(factor),
        query_depth: 0,
    };
    let _ = factor.visit_erased(&mut references);
    references.outputs.finish(references.candidates)
}

struct References<'a> {
    prefix: &'a Scope,
    ancestors: &'a [Scope],
    nested: WildcardOwners,
    candidates: FxHashSet<usize>,
    outputs: OutputUses,
    query_depth: usize,
}

impl References<'_> {
    fn qualified(&mut self, qualifier: &str, column: Option<&str>) {
        if self.nested.contains(qualifier) {
            return;
        }
        let scopes = std::iter::once(self.prefix).chain(self.ancestors.iter().rev());
        let Some(prefix) = scopes
            .clone()
            .find(|scope| scope.bindings.contains_key(qualifier))
        else {
            let short = relation_suffix_key(qualifier);
            if let Some(prefix) = scopes
                .clone()
                .find(|scope| scope.bindings.contains_key(short))
            {
                self.candidates.extend(
                    prefix
                        .physical_inputs
                        .iter()
                        .filter(|input| input.qualifier == short && input.relation == short)
                        .filter_map(|input| input.candidate),
                );
            }
            return;
        };
        if let Some(index) = prefix.bindings.get(qualifier).copied().flatten() {
            self.candidates.insert(index);
        } else if let Some(output) = prefix.join_outputs.get(qualifier) {
            self.candidates.extend(output.candidates.iter().copied());
        } else if let Some(columns) = prefix.using_aliases.get(qualifier) {
            for (name, sources) in columns.iter() {
                if column.is_none_or(|column| column == name) {
                    self.candidates
                        .extend(sources.iter().map(|source| source.index));
                }
            }
        }
        if let Some(dependencies) = prefix.lateral_outputs.get(qualifier) {
            self.candidates.extend(dependencies.for_column(column));
        }
    }

    fn bare(&mut self, column: &str) {
        let scopes = std::iter::once(self.prefix).chain(self.ancestors.iter().rev());
        for scope in scopes.clone() {
            if preceding_column(scope, column, &mut self.candidates) {
                return;
            }
            if scope.inputs > scope.known_inputs {
                break;
            }
        }
        for scope in scopes {
            self.candidates.extend(scope.candidates.iter().copied());
            for output in scope.join_outputs.values() {
                self.candidates.extend(output.candidates.iter().copied());
            }
            self.candidates.extend(
                scope
                    .lateral_outputs
                    .values()
                    .flat_map(|output| &output.all),
            );
        }
    }
}

impl Visitor for References<'_> {
    type Break = ();

    fn pre_visit_query(&mut self, query: &Query) -> ControlFlow<()> {
        self.query_depth += 1;
        self.nested.enter_query(query);
        self.outputs.add_order_labels(query);
        ControlFlow::Continue(())
    }

    fn post_visit_query(&mut self, _: &Query) -> ControlFlow<()> {
        self.query_depth -= 1;
        self.nested.leave_query();
        ControlFlow::Continue(())
    }

    fn pre_visit_select(&mut self, select: &Select) -> ControlFlow<()> {
        self.nested.enter_select(select);
        self.outputs.add_distinct_labels(select);
        for item in &select.projection {
            if let SelectItem::QualifiedWildcard(
                SelectItemQualifiedWildcardKind::ObjectName(name),
                _,
            ) = item
            {
                self.qualified(&local_relation_key(name), None);
            }
        }
        ControlFlow::Continue(())
    }

    fn post_visit_select(&mut self, select: &Select) -> ControlFlow<()> {
        self.nested.leave_select(select);
        ControlFlow::Continue(())
    }

    fn pre_visit_table_factor(&mut self, factor: &TableFactor) -> ControlFlow<()> {
        self.nested.enter_factor(factor);
        for name in factor_wildcards(factor) {
            self.qualified(&local_relation_key(name), None);
        }
        ControlFlow::Continue(())
    }

    fn post_visit_table_factor(&mut self, factor: &TableFactor) -> ControlFlow<()> {
        self.nested.leave_factor(factor);
        ControlFlow::Continue(())
    }

    fn pre_visit_expr(&mut self, expr: &Expr) -> ControlFlow<()> {
        self.outputs.enter(expr, &mut self.candidates);
        self.nested.enter_expression(expr);
        match expr {
            Expr::Identifier(name) if !self.outputs.labels.contains(&std::ptr::from_ref(expr)) => {
                let name = ident_key(name);
                if !self.nested.contains_column(&name)
                    && !self.nested.contains(&relation_part_key(&name))
                {
                    self.bare(&name);
                }
            }
            Expr::CompoundIdentifier(parts) => {
                if let Some((name, qualifier)) = column_reference(parts) {
                    self.qualified(&qualifier, Some(&ident_key(name)));
                }
            }
            Expr::QualifiedWildcard(name, _) => self.qualified(&local_relation_key(name), None),
            Expr::Function(function) => {
                if self.query_depth == 1 {
                    self.outputs.include_row_function(function);
                }
                for name in function_wildcards(function) {
                    self.qualified(&local_relation_key(name), None);
                }
            }
            _ => {}
        }
        ControlFlow::Continue(())
    }

    fn post_visit_expr(&mut self, expr: &Expr) -> ControlFlow<()> {
        self.nested.leave_expression(expr);
        self.outputs.leave(expr, &mut self.candidates);
        ControlFlow::Continue(())
    }
}
