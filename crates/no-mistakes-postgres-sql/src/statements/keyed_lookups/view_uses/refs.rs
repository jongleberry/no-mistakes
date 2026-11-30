mod bare;
mod grouping;
pub(super) mod qualified;

use super::{embedding, Audit, Scope};
use crate::idents::{ident_key, object_name_identity, relation_part_key};
use bare::{bare_read, record_bare_row_read};
use sqlparser::ast::{Expr, Function, FunctionArg, FunctionArguments, SelectItem};

impl Audit {
    pub(super) fn candidate(&self, qualifier: &str) -> Option<usize> {
        self.selects
            .iter()
            .rev()
            .find_map(|scope| scope.bindings.get(qualifier))
            .copied()
            .flatten()
    }

    pub(super) fn disallow_wildcard(&mut self, qualifier: &str) {
        if let Some(scope) = self
            .selects
            .iter()
            .rev()
            .find(|scope| scope.bindings.contains_key(qualifier))
        {
            Self::mark_wildcard(&mut self.candidates, scope, qualifier);
        }
    }

    fn mark_wildcard(candidates: &mut [super::Candidate], scope: &Scope, qualifier: &str) {
        if let Some(index) = scope.bindings.get(qualifier).copied().flatten() {
            candidates[index].other_use = true;
        }
        if let Some(output) = scope.join_outputs.get(qualifier) {
            for &index in &output.candidates {
                candidates[index].other_use = true;
            }
        }
    }

    pub(super) fn inspect_function(&mut self, expr: *const Expr, function: &Function) {
        use embedding::RowArgument;
        if let FunctionArguments::List(args) = &function.args {
            for arg in &args.args {
                if let FunctionArg::ExprNamed {
                    name: name @ Expr::Identifier(_),
                    ..
                } = arg
                {
                    self.row_refs.insert(std::ptr::from_ref(name));
                }
            }
        }
        let mut embedded_wildcard = None;
        if self.projection_calls.remove(&expr) {
            match embedding::whole_row(function) {
                Some(RowArgument::Bare(row, alias)) => {
                    let name = ident_key(alias);
                    if let Some(index) = self.candidate(&relation_part_key(&name)) {
                        let read = bare_read(&self.selects, index, name);
                        self.candidates[index].row_arguments.push(read);
                        self.row_refs.insert(std::ptr::from_ref(row));
                    }
                }
                Some(RowArgument::Qualified(row, name)) => {
                    if let Some(index) = self.candidate(&object_name_identity(name)) {
                        self.candidates[index].embedded = true;
                        embedded_wildcard = Some(std::ptr::from_ref(name));
                        if let Some(row) = row {
                            self.row_refs.insert(std::ptr::from_ref(row));
                        }
                    }
                }
                None => {}
            }
        }
        for name in embedding::qualified_wildcard_args(function) {
            if embedded_wildcard != Some(std::ptr::from_ref(name)) {
                self.disallow_wildcard(&object_name_identity(name));
            }
        }
    }

    pub(super) fn inspect_bare_identifier(&mut self, name: &str, expr: *const Expr) {
        let is_output_alias = self.queries.last().is_some_and(|query| {
            query.sort_names.contains(&expr)
                && (query.set_output_only
                    || query.wrapped_outputs.contains(name)
                    || query.retained_scope
                        && self
                            .selects
                            .last()
                            .is_some_and(|scope| scope.output_aliases.contains(name)))
        });
        if is_output_alias || self.inspect_group_alias(name, expr) {
            return;
        }
        let qualifier = relation_part_key(name);
        for position in (0..self.selects.len()).rev() {
            let scope = &self.selects[position];
            if scope.known_columns.contains(name) {
                return;
            }
            if let Some(index) = scope.bindings.get(&qualifier).copied() {
                if let Some(index) = index {
                    record_bare_row_read(
                        &mut self.candidates[index],
                        bare_read(&self.selects, index, name.to_owned()),
                    );
                } else if let Some(output) = scope.join_outputs.get(&qualifier) {
                    for &index in &output.candidates {
                        record_bare_row_read(
                            &mut self.candidates[index],
                            bare_read(&self.selects[position..], index, name.to_owned()),
                        );
                    }
                }
                return;
            }
            if scope.inputs > scope.known_inputs {
                for output in scope.join_outputs.values() {
                    qualified::record_output_column(output, name, &mut self.candidates);
                }
                if let Some(index) = scope.sole_candidate() {
                    self.candidates[index].other_use = true;
                } else if !scope.candidates.is_empty() {
                    self.selects[position]
                        .unqualified_columns
                        .insert(name.to_owned());
                }
                bare::record_correlated_columns(
                    &self.selects,
                    position,
                    name,
                    &mut self.candidates,
                );
                return;
            }
        }
    }

    pub(super) fn finish_select(&mut self) {
        let Some(scope) = self.selects.pop() else {
            return;
        };
        let columns: Vec<_> = scope.unqualified_columns.into_iter().collect();
        for index in scope.candidates {
            let candidate_columns = &mut self.candidates[index].unqualified_columns;
            candidate_columns.extend(columns.iter().cloned());
            candidate_columns.sort_unstable();
            candidate_columns.dedup();
        }
    }

    pub(super) fn inspect_projection(&mut self, item: &SelectItem, scope: &Scope) {
        use sqlparser::ast::SelectItemQualifiedWildcardKind as Qualified;
        match item {
            SelectItem::Wildcard(_) => {
                for index in scope.candidates.iter().chain(
                    scope
                        .join_outputs
                        .values()
                        .flat_map(|output| &output.candidates),
                ) {
                    self.candidates[*index].other_use = true;
                }
            }
            SelectItem::QualifiedWildcard(Qualified::ObjectName(name), _) => {
                let qualifier = object_name_identity(name);
                if scope.bindings.contains_key(&qualifier) {
                    Self::mark_wildcard(&mut self.candidates, scope, &qualifier);
                } else {
                    self.disallow_wildcard(&qualifier);
                }
            }
            SelectItem::UnnamedExpr(expr) | SelectItem::ExprWithAlias { expr, .. } => {
                embedding::projection_functions(expr, &mut self.projection_calls);
            }
            _ => {}
        }
    }
}

impl Scope {
    pub(super) fn sole_candidate(&self) -> Option<usize> {
        (self.inputs == self.known_inputs + 1)
            .then(|| self.bindings.values().flatten().next().copied())
            .flatten()
    }
}
