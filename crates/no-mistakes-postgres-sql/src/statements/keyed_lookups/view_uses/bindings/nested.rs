use super::{ident_key, relation_part_key, Bindings, FxHashSet, PhysicalInput};
use sqlparser::ast::{Expr, JoinConstraint, TableAlias, TableFactor, TableWithJoins};

#[derive(Clone)]
pub(in super::super) struct JoinOutput {
    pub(in super::super) physical_inputs: Vec<PhysicalInput>,
    pub(in super::super) opaque_input: bool,
    pub(in super::super) candidates: Vec<usize>,
    pub(in super::super) known_columns: FxHashSet<String>,
    pub(in super::super) renamed: bool,
}

impl<'a> Bindings<'a> {
    pub(super) fn register_nested(
        &mut self,
        factor: &'a TableFactor,
        join: &'a TableWithJoins,
        alias: Option<&TableAlias>,
        candidate: bool,
        constraint: Option<&'a JoinConstraint>,
        selection: Option<(&Expr, bool)>,
    ) {
        if let Some(alias) = alias {
            let outer = std::mem::take(&mut self.scope);
            let enclosing_on = std::mem::take(&mut self.enclosing_on);
            self.join_chain(join, candidate, false, None);
            self.enclosing_on = enclosing_on;
            let inner = std::mem::replace(&mut self.scope, outer);
            let qualifier = relation_part_key(&ident_key(&alias.name));
            let candidates = inner
                .candidates
                .iter()
                .chain(
                    inner
                        .join_outputs
                        .values()
                        .flat_map(|output| &output.candidates),
                )
                .copied()
                .collect();
            let renamed = !alias.columns.is_empty();
            let known_columns = if renamed {
                Default::default()
            } else {
                inner
                    .known_columns
                    .iter()
                    .chain(
                        inner
                            .join_outputs
                            .values()
                            .flat_map(|output| &output.known_columns),
                    )
                    .cloned()
                    .collect()
            };
            let renamed = renamed || inner.join_outputs.values().any(|output| output.renamed);
            let physical_inputs = inner
                .physical_inputs
                .iter()
                .chain(
                    inner
                        .join_outputs
                        .values()
                        .flat_map(|output| &output.physical_inputs),
                )
                .cloned()
                .collect();
            let opaque_input = renamed
                || inner.inputs
                    > inner.known_inputs + inner.physical_inputs.len() + inner.join_outputs.len()
                || inner
                    .join_outputs
                    .values()
                    .any(|output| output.opaque_input);
            self.scope.join_outputs.insert(
                qualifier.clone(),
                JoinOutput {
                    candidates,
                    physical_inputs,
                    opaque_input,
                    known_columns,
                    renamed,
                },
            );
            self.scope
                .nested_joins
                .insert(std::ptr::from_ref(factor), inner);
            self.scope.inputs += 1;
            self.scope.bindings.insert(qualifier, None);
        } else {
            let sole = join.joins.is_empty() && selection.is_some_and(|(_, sole)| sole);
            let depth = self.enclosing_on.len();
            if let Some(JoinConstraint::On(predicate)) = constraint {
                self.enclosing_on.push(predicate);
            }
            self.join_chain(join, candidate, sole, selection.map(|(expr, _)| expr));
            self.enclosing_on.truncate(depth);
        }
    }
}
