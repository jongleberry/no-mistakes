use super::{lateral, using::UsingSources, Bindings, Candidate, PhysicalInput};
use crate::fx::FxHashMap;
use crate::idents::{ident_key, relation_part_key};
use crate::statements::keyed_lookups::query::outputs::wildcard_owners::local_relation_key;
use crate::statements::keyed_lookups::table::{
    derived_columns, factor_alias, factor_qualifier, query_columns,
};
use sqlparser::ast::{Spanned, TableFactor};
use std::sync::Arc;

#[derive(Default)]
pub(super) struct Operand {
    pub(super) merged_using: UsingSources,
    pub(super) dependencies: Option<Arc<lateral::LateralDependencies>>,
    pub(super) merged_value_dependencies: FxHashMap<String, lateral::RowDependencies>,
    pub(super) null_matches: FxHashMap<String, lateral::RowDependencies>,
}

impl<'a> Bindings<'a> {
    pub(in crate::statements::keyed_lookups::view_uses) fn register_root(
        &mut self,
        factor: &'a TableFactor,
        candidate: bool,
    ) -> lateral::RowDependencies {
        let operand = self.register(factor, candidate, &[]);
        super::using::append_outputs(&mut self.scope.merged_using, operand.merged_using);
        self.scope
            .merged_value_dependencies
            .extend(operand.merged_value_dependencies);
        operand
            .dependencies
            .map(|dependencies| dependencies.all.clone())
            .unwrap_or_default()
    }
    pub(super) fn register(
        &mut self,
        factor: &'a TableFactor,
        candidate: bool,
        match_columns: &[String],
    ) -> Operand {
        let lateral = matches!(
            factor,
            TableFactor::Derived { lateral: true, .. }
                | TableFactor::Table { args: Some(_), .. }
                | TableFactor::TableFunction { .. }
                | TableFactor::Function { .. }
                | TableFactor::UNNEST { .. }
                | TableFactor::XmlTable { .. }
                | TableFactor::JsonTable { .. }
        );
        if lateral || matches!(factor, TableFactor::NestedJoin { alias: Some(_), .. }) {
            let mut prefix = self.finished_roots.snapshot();
            prefix.merge(self.scope.snapshot());
            self.scope
                .preceding
                .insert(std::ptr::from_ref(factor), prefix);
        }
        let name = match factor {
            TableFactor::Table {
                name, args: None, ..
            } => Some(name),
            TableFactor::NestedJoin {
                table_with_joins,
                alias,
            } => {
                return self.register_nested(
                    factor,
                    table_with_joins,
                    alias.as_ref(),
                    candidate,
                    match_columns,
                )
            }
            _ => None,
        };
        self.scope.inputs += 1;
        let qualifier = factor_qualifier(factor).map(|name| relation_part_key(&name));
        let alias = factor_alias(factor);
        let cte_entry = name
            .filter(|name| name.0.len() == 1)
            .and_then(|name| name.0[0].as_ident())
            .and_then(|ident| self.ctes.resolve(&ident_key(ident)));
        let columns = cte_entry
            .and_then(|entry| entry.resolved_columns(alias))
            .or_else(|| {
                let TableFactor::Derived {
                    subquery,
                    lateral: true,
                    ..
                } = factor
                else {
                    return derived_columns(factor);
                };
                let prefix = &self.scope.preceding[&std::ptr::from_ref(factor)];
                let cte = |name: &str| self.ctes.resolve(name)?.single_output.clone();
                let column = |name: &str| {
                    prefix.visible_single_column(&self.lateral_ancestors, self.outer, name)
                };
                query_columns(subquery, alias, Some(&cte), Some(&column))
            });
        if let Some(columns) = &columns {
            self.scope.known_inputs += 1;
            self.scope.known_columns.extend(columns.iter().cloned());
            if let Some(qualifier) = &qualifier {
                self.scope
                    .derived_columns
                    .insert(qualifier.clone(), columns.clone());
            }
        } else if let Some(entry) = cte_entry {
            let names = entry.alias_columns(alias);
            if !names.is_empty() {
                self.scope.known_columns.extend(names.iter().cloned());
                if let Some(qualifier) = &qualifier {
                    self.scope.explicit_columns.insert(qualifier.clone(), names);
                }
            }
        } else if let Some(alias) =
            alias.filter(|_| lateral || matches!(factor, TableFactor::Derived { .. }))
        {
            let names: Vec<_> = alias
                .columns
                .iter()
                .map(|column| ident_key(&column.name))
                .collect();
            self.scope.known_columns.extend(names.iter().cloned());
            if let Some(qualifier) = &qualifier {
                self.scope.explicit_columns.insert(qualifier.clone(), names);
            }
        }
        let dependencies = if lateral {
            let prefix = &self.scope.preceding[&std::ptr::from_ref(factor)];
            let dependencies = lateral::dependencies(
                factor,
                prefix,
                &self.lateral_ancestors,
                self.outer,
                self.ctes,
            );
            (!dependencies.all.is_empty()).then(|| Arc::new(dependencies))
        } else {
            None
        };
        let operand = Operand {
            dependencies,
            ..Operand::default()
        };
        let Some(qualifier) = qualifier else {
            self.scope
                .record_unbound(columns, operand.dependencies.as_deref());
            return operand;
        };
        if let Some(dependencies) = &operand.dependencies {
            if columns.is_none()
                && alias.is_none_or(|alias| alias.columns.is_empty())
                && crate::statements::table_function::could_expose_unnest_alias(factor)
            {
                self.scope
                    .possible_scalar_functions
                    .insert(qualifier.clone());
            }
            self.scope
                .lateral_outputs
                .insert(qualifier.clone(), Arc::clone(dependencies));
        }
        let physical = name.filter(|_| cte_entry.is_none());
        let column_aliases: Vec<_> = alias
            .into_iter()
            .flat_map(|alias| &alias.columns)
            .map(|column| ident_key(&column.name))
            .collect();
        let index = physical.filter(|_| candidate).map(|name| {
            let relation = local_relation_key(name);
            let at = name.span().start;
            let index = self.candidates.len();
            let mut candidate = Candidate::unembedded(relation, at);
            candidate.unaliased = (alias.is_none() && name.0.len() == 1).then(|| qualifier.clone());
            candidate.column_aliases = column_aliases.clone();
            self.candidates.push(candidate);
            self.scope.candidates.push(index);
            index
        });
        if let Some(name) = physical {
            self.scope.physical_inputs.push(PhysicalInput {
                qualifier: qualifier.clone(),
                candidate: index,
                relation: local_relation_key(name),
                column_aliases,
                unqualified: alias.is_none() && name.0.len() == 1,
                bare_system_columns: false,
            });
        }
        self.scope.bindings.insert(qualifier, index);
        if alias.is_none() {
            if let Some(name) = name.filter(|name| name.0.len() > 1) {
                self.scope.bindings.insert(local_relation_key(name), index);
            }
        }
        operand
    }
}
