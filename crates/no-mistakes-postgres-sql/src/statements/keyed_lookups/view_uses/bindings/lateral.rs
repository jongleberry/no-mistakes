use super::Scope;
use crate::erased_visit::VisitErased;
use crate::fx::FxHashSet;
use crate::idents::{ident_key, relation_part_key, relation_suffix_key};
use crate::statements::keyed_lookups::query::outputs::wildcard_owners::{
    function_wildcards, local_relation_key, WildcardOwners,
};
use sqlparser::ast::{
    Expr, FunctionArg, FunctionArgExpr, Query, Select, SelectItem, SelectItemQualifiedWildcardKind,
    TableFactor, Visitor,
};
use std::ops::ControlFlow;

pub(super) fn dependencies(
    factor: &TableFactor,
    prefix: &Scope,
    ancestors: &[Scope],
) -> FxHashSet<usize> {
    let mut references = References {
        prefix,
        ancestors,
        nested: WildcardOwners::default(),
        candidates: FxHashSet::default(),
    };
    let _ = factor.visit_erased(&mut references);
    references.candidates
}

struct References<'a> {
    prefix: &'a Scope,
    ancestors: &'a [Scope],
    nested: WildcardOwners,
    candidates: FxHashSet<usize>,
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
                .into_iter()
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
            self.candidates.extend(dependencies);
        }
    }

    fn bare(&mut self) {
        for scope in std::iter::once(self.prefix).chain(self.ancestors.iter().rev()) {
            self.candidates.extend(scope.candidates.iter().copied());
            for output in scope.join_outputs.values() {
                self.candidates.extend(output.candidates.iter().copied());
            }
            self.candidates
                .extend(scope.lateral_outputs.values().flatten());
        }
    }
}

impl Visitor for References<'_> {
    type Break = ();

    fn pre_visit_query(&mut self, query: &Query) -> ControlFlow<()> {
        self.nested.enter_query(query);
        ControlFlow::Continue(())
    }

    fn post_visit_query(&mut self, _: &Query) -> ControlFlow<()> {
        self.nested.leave_query();
        ControlFlow::Continue(())
    }

    fn pre_visit_select(&mut self, select: &Select) -> ControlFlow<()> {
        self.nested.enter_select(select);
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
        let args: &[FunctionArg] = match factor {
            TableFactor::Function { args, .. } => args,
            TableFactor::Table {
                args: Some(args), ..
            } => &args.args,
            _ => &[],
        };
        for arg in args {
            let value = match arg {
                FunctionArg::Named { arg, .. }
                | FunctionArg::ExprNamed { arg, .. }
                | FunctionArg::Unnamed(arg) => arg,
            };
            if let FunctionArgExpr::QualifiedWildcard(name) = value {
                self.qualified(&local_relation_key(name), None);
            }
        }
        ControlFlow::Continue(())
    }

    fn post_visit_table_factor(&mut self, factor: &TableFactor) -> ControlFlow<()> {
        self.nested.leave_factor(factor);
        ControlFlow::Continue(())
    }

    fn pre_visit_expr(&mut self, expr: &Expr) -> ControlFlow<()> {
        self.nested.enter_expression(expr);
        match expr {
            Expr::Identifier(_) => self.bare(),
            Expr::CompoundIdentifier(parts) if parts.len() > 1 => {
                let (name, qualifier) = parts.split_last().unwrap();
                let qualifier = if qualifier.len() == 3 {
                    &qualifier[1..]
                } else {
                    qualifier
                };
                let qualifier = qualifier
                    .iter()
                    .map(|part| relation_part_key(&ident_key(part)))
                    .collect::<Vec<_>>()
                    .join(".");
                self.qualified(&qualifier, Some(&ident_key(name)));
            }
            Expr::QualifiedWildcard(name, _) => self.qualified(&local_relation_key(name), None),
            Expr::Function(function) => {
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
        ControlFlow::Continue(())
    }
}
