use super::{LateralDependencies, References, RowDependencies, RowDependency, Scope};
use crate::idents::relation_part_key;
use crate::statement_facts::SqlViewKeyCondition;
use crate::statements::keyed_lookups::table::factor_alias;
use sqlparser::ast::TableFactor;

impl Scope {
    pub(in super::super) fn record_named_opaque_lateral(
        &mut self,
        factor: &TableFactor,
        qualifier: &str,
        output: &LateralDependencies,
    ) {
        if matches!(factor, TableFactor::Derived { .. }) {
            self.opaque_lateral_columns
                .extend(output.all.iter().cloned());
        } else if factor_alias(factor).is_none_or(|alias| alias.columns.is_empty())
            && crate::statements::table_function::could_expose_unnest_alias(factor)
        {
            self.possible_scalar_functions.insert(qualifier.to_owned());
        }
    }
}

impl References<'_> {
    pub(super) fn bare(&mut self, column: &str) {
        let scopes = std::iter::once(self.prefix).chain(self.ancestors.iter().rev());
        let mut visible = scopes.clone().chain(self.outer.iter().rev());
        let mut misses = self.nested.missing_columns(column);
        for scope in visible.clone() {
            let mut dependencies = RowDependencies::default();
            if preceding_column(scope, column, &mut dependencies) {
                self.candidates
                    .extend(dependencies.into_iter().map(|dep| dep.guarded(&misses)));
                return;
            }
            possible_columns(scope, column, &mut self.candidates, &mut misses);
        }
        let qualifier = relation_part_key(column);
        if self.nested.contains(&qualifier) {
            return;
        }
        if visible.any(|scope| scope.bindings.contains_key(&qualifier)) {
            let previous = std::mem::take(&mut self.candidates);
            self.qualified(&qualifier, None);
            let row = std::mem::replace(&mut self.candidates, previous);
            self.candidates
                .extend(row.into_iter().map(|dep| dep.guarded(&misses)));
            return;
        }
        for scope in scopes {
            let candidates = scope.candidates.iter().chain(
                scope
                    .join_outputs
                    .values()
                    .flat_map(|output| &output.candidates),
            );
            self.candidates.extend(
                candidates
                    .copied()
                    .map(|index| RowDependency::from(index).guarded(&misses)),
            );
            self.candidates.extend(
                scope
                    .lateral_outputs
                    .values()
                    .flat_map(|output| &output.all)
                    .cloned()
                    .map(|dep| dep.guarded(&misses)),
            );
        }
    }
}

pub(in super::super) fn possible_columns(
    scope: &Scope,
    column: &str,
    references: &mut RowDependencies,
    misses: &mut Vec<SqlViewKeyCondition>,
) {
    references.extend(
        scope
            .opaque_lateral_columns
            .iter()
            .cloned()
            .map(|dependency| {
                dependency
                    .guarded(misses)
                    .guarded(&[SqlViewKeyCondition::Unknown])
            }),
    );
    let qualifier = relation_part_key(column);
    if scope.possible_scalar_functions.contains(&qualifier) {
        if let Some(output) = scope.lateral_outputs.get(&qualifier) {
            references.extend(output.all.iter().cloned().map(|dependency| {
                dependency
                    .guarded(misses)
                    .guarded(&[SqlViewKeyCondition::Unknown])
            }));
        }
    }
    let mut next_misses = Vec::new();
    for input in scope.visible_physical_inputs() {
        next_misses.push(input.column_condition(column, false));
        let presence = input.column_condition(column, true);
        let row = input.candidate.into_iter().map(RowDependency::from);
        let match_dependencies = scope.null_match_dependencies(&input.qualifier, Some(column));
        references.extend(
            row.chain(match_dependencies.cloned())
                .map(|dep| dep.guarded(misses).guarded(std::slice::from_ref(&presence))),
        );
    }
    misses.extend(next_misses);
}

pub(in super::super) fn preceding_column(
    scope: &super::Scope,
    column: &str,
    references: &mut RowDependencies,
) -> bool {
    let merged = scope
        .merged_using
        .get(column)
        .filter(|sources| !super::super::catalog_only(sources));
    if let Some(sources) = merged {
        references.extend(sources.iter().map(|source| {
            let presence = source.column_presence(column);
            RowDependency::from(source.index).guarded(presence.as_slice())
        }));
    }
    if let Some(dependencies) = scope.merged_value_dependencies.get(column) {
        references.extend(dependencies.iter().cloned());
        return true;
    }
    let mut resolved = merged.is_some();
    if let Some(dependencies) = scope.unbound_columns.get(column) {
        resolved = true;
        references.extend(dependencies.iter().cloned());
    }
    for (qualifier, columns) in scope.derived_columns.iter().chain(&scope.explicit_columns) {
        if columns.iter().any(|name| name == column) {
            resolved = true;
            if let Some(dependencies) = scope.lateral_outputs.get(qualifier) {
                references.extend(dependencies.for_column(Some(column)));
            }
            references.extend(
                scope
                    .null_match_dependencies(qualifier, Some(column))
                    .cloned(),
            );
        }
    }
    for (qualifier, output) in &scope.join_outputs {
        let known = output.known_columns.contains(column);
        if known || output.explicit_aliases.contains(column) {
            resolved = true;
            let target_column = known.then_some(column);
            references.extend(output.column_dependencies(target_column));
            if let Some(dependencies) = scope.lateral_outputs.get(qualifier) {
                references.extend(dependencies.for_column(target_column));
            }
            references.extend(
                scope
                    .null_match_dependencies(qualifier, target_column)
                    .cloned(),
            );
        }
    }
    for input in &scope.physical_inputs {
        if input.column_aliases.iter().any(|name| name == column) {
            resolved = true;
            references.extend(input.candidate.map(super::RowDependency::from));
            references.extend(
                scope
                    .null_match_dependencies(&input.qualifier, Some(column))
                    .cloned(),
            );
        }
    }
    resolved
}
