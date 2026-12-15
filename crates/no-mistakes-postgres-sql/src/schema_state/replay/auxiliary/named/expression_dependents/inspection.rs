use super::{arguments::Reference, Dependencies, DroppedObject, RelationKey};
use crate::erased_visit_fn::visit_expressions;
use crate::schema_state::{SchemaCoverageCategory as Cat, SchemaProvenance, SchemaRelation};
use sqlparser::ast::Expr;
use std::collections::{BTreeMap, BTreeSet};
use std::ops::ControlFlow;

pub(super) struct Inspection<'a> {
    pub(super) object: DroppedObject<'a>,
    pub(super) unknown: BTreeSet<Cat>,
    pub(super) columns: BTreeMap<String, String>,
}

impl Inspection<'_> {
    pub(super) fn drop_local(
        &mut self,
        key: &RelationKey,
        relation: &mut SchemaRelation,
        deps: &mut Dependencies,
    ) {
        if self.depends_on(
            relation.partition_key_ast.iter().map(Box::as_ref),
            &[Cat::Partitions],
            Some(&relation.provenance),
        ) {
            deps.tables.push(key.clone());
            return;
        }
        relation.triggers.retain(|_, trigger| {
            if let DroppedObject::Function {
                key, introduced_at, ..
            } = self.object
            {
                if key == &trigger.function {
                    if introduced_at.is_some() {
                        return false;
                    }
                    self.unknown.insert(Cat::Triggers);
                }
            }
            !self.depends_on(
                trigger.ast.condition.iter(),
                &[Cat::Triggers],
                Some(&trigger.provenance),
            )
        });
        relation.policies.retain(|_, policy| {
            let using = self.depends_on(
                policy.using_ast.iter().map(Box::as_ref),
                &[Cat::Rls],
                policy.using_provenance.as_ref(),
            );
            !using
                && !self.depends_on(
                    policy.check_ast.iter().map(Box::as_ref),
                    &[Cat::Rls],
                    policy.check_provenance.as_ref(),
                )
        });
        let mut uncertain_check = false;
        relation.check_constraints.retain(|_, check| {
            // Operator lookup happened when the CHECK was bound, before the drop.
            if matches!(self.object, DroppedObject::UntrackedFunction(_, true))
                && check.catalog_first
                && relation.coverage.columns.is_proven()
                && check
                    .expression
                    .as_deref()
                    .is_some_and(|expr| super::operators::builtin_check(expr, &relation.columns))
            {
                return true;
            }
            let bound = self.depends_with_routine_casts(
                check.expression.iter().map(Box::as_ref),
                &[Cat::Constraints],
                Some(check.binding_provenance()),
                &check.domain_casts,
            );
            if self.unknown.remove(&Cat::Constraints) {
                check.possibly_dropped = true;
                uncertain_check = true;
            }
            !bound
        });
        if uncertain_check {
            self.unknown.insert(Cat::Constraints);
        }
        relation.indexes.retain(|name, index| {
            let dependent = index.ast.as_ref().is_some_and(|ast| {
                self.depends_with_routine_casts(
                    crate::schema_state::replay::indexes_sequences::index_expressions(ast),
                    &[Cat::Indexes],
                    Some(&index.provenance),
                    &index.domain_casts,
                )
            });
            if dependent {
                deps.indexes.push((key.clone(), name.clone()));
            }
            !dependent
        });
        for column in &mut relation.columns {
            if self.depends_with_routine_casts(
                column.default_ast.iter().map(Box::as_ref),
                &[Cat::Columns],
                column.default_provenance.as_ref(),
                &column.default_domain_casts,
            ) {
                column.default_ast = None;
                column.default_domain_casts.clear();
                column.default_expression = None;
                column.default_provenance = None;
                column.default_sequence = None;
            }
            if self.depends_with_cast_types(
                column.generated_ast.iter().map(Box::as_ref),
                &[Cat::Columns, Cat::Constraints, Cat::Indexes],
                column.generated_provenance.as_ref(),
                &column.generated_domain_casts,
            ) {
                deps.columns.push((key.clone(), column.name.clone()));
            }
        }
    }

    fn depends_on<'a>(
        &mut self,
        exprs: impl IntoIterator<Item = &'a Expr>,
        categories: &[Cat],
        established: Option<&SchemaProvenance>,
    ) -> bool {
        self.depends_with_cast_types(exprs, categories, established, &BTreeMap::new())
    }

    fn depends_with_routine_casts<'a>(
        &mut self,
        exprs: impl IntoIterator<Item = &'a Expr>,
        categories: &[Cat],
        established: Option<&SchemaProvenance>,
        cast_types: &BTreeMap<String, String>,
    ) -> bool {
        if matches!(self.object, DroppedObject::Function { .. }) {
            self.depends_with_cast_types(exprs, categories, established, cast_types)
        } else {
            self.depends_on(exprs, categories, established)
        }
    }

    fn depends_with_cast_types<'a>(
        &mut self,
        exprs: impl IntoIterator<Item = &'a Expr>,
        categories: &[Cat],
        established: Option<&SchemaProvenance>,
        cast_types: &BTreeMap<String, String>,
    ) -> bool {
        use super::super::super::relations::has_query;

        let mut unresolved = false;
        let no_columns = BTreeMap::new();
        let bound = exprs.into_iter().any(|expr| {
            let columns = if categories.contains(&Cat::Rls) && has_query(expr) {
                &no_columns
            } else {
                &self.columns
            };
            visit_expressions(expr, |node| {
                match self
                    .object
                    .reference(node, columns, cast_types, established)
                {
                    Some(Reference::Bound) => return ControlFlow::Break(()),
                    Some(Reference::Unresolved) => {
                        unresolved = true;
                    }
                    None => {}
                }
                ControlFlow::Continue(())
            })
            .is_break()
        });
        if unresolved && !bound {
            self.unknown.extend(categories);
        }
        bound
    }
}
