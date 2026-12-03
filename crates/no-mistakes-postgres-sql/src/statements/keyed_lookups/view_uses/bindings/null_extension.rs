use super::{input::Operand, lateral::RowDependencies, Scope};
use crate::fx::FxHashSet;
use crate::idents::relation_suffix_key;
use crate::statement_facts::{
    SqlSchemaQualifiedViewRead, SqlViewKeyCondition, SqlViewKeyDependencies,
};
use sqlparser::ast::JoinOperator;

mod output;
pub(super) use output::NullableJoinOutput;

pub(super) struct NullExtension {
    preceding: FxHashSet<String>,
    preceding_unbound: FxHashSet<String>,
    left: bool,
    right: bool,
}

impl NullExtension {
    pub(super) fn before_join(scope: &Scope, join: &JoinOperator) -> Option<Self> {
        let (left, right) = match join {
            JoinOperator::Left(_) | JoinOperator::LeftOuter(_) => (false, true),
            JoinOperator::Right(_) | JoinOperator::RightOuter(_) => (true, false),
            JoinOperator::FullOuter(_) => (true, true),
            _ => return None,
        };
        Some(Self {
            preceding: scope.bindings.keys().cloned().collect(),
            preceding_unbound: scope.unbound_columns.keys().cloned().collect(),
            left,
            right,
        })
    }

    pub(super) fn apply(
        self,
        scope: &mut Scope,
        right: &mut Operand,
        dependencies: &RowDependencies,
    ) {
        if !dependencies.is_empty() && self.left {
            for column in scope.merged_value_dependencies.values_mut() {
                column.extend(dependencies.iter().cloned());
            }
        }
        if !dependencies.is_empty() && self.right {
            for column in right.merged_value_dependencies.values_mut() {
                column.extend(dependencies.iter().cloned());
            }
        }
        if !dependencies.is_empty() {
            for (column, value) in &mut scope.unbound_columns {
                let affected = if self.preceding_unbound.contains(column) {
                    self.left
                } else {
                    self.right
                };
                if affected {
                    value.extend(dependencies.iter().cloned());
                }
            }
        }
        for qualifier in scope.bindings.keys().filter(|name| {
            if self.preceding.contains(*name) {
                self.left
            } else {
                self.right
            }
        }) {
            scope.null_extended.insert(qualifier.clone());
            if !dependencies.is_empty() {
                scope
                    .null_matches
                    .entry(qualifier.clone())
                    .or_default()
                    .extend(dependencies.iter().cloned());
            }
        }
    }
}

pub(super) fn may_be_null_extended(
    scope: &Scope,
    outer: &[Scope],
    qualifier: &str,
    column: &str,
    conditions: &mut SqlViewKeyDependencies,
) -> bool {
    let bare = relation_suffix_key(qualifier);
    let mut default_binding = false;
    for scope in std::iter::once(scope).chain(outer.iter().rev()) {
        if scope.bindings.contains_key(qualifier) {
            let nullable = scope.null_extended.contains(qualifier)
                || scope
                    .join_outputs
                    .get(qualifier)
                    .and_then(|output| output.nullable.as_ref())
                    .is_some_and(|output| output.affects(Some(column)));
            if nullable && default_binding {
                conditions.push(vec![schema_guard(qualifier, false)]);
            }
            return nullable && !default_binding;
        }
        if !default_binding
            && bare != qualifier
            && scope
                .physical_inputs
                .iter()
                .any(|input| input.unqualified && input.relation == bare)
        {
            default_binding = true;
            if scope.null_extended.contains(bare) {
                conditions.push(vec![schema_guard(qualifier, true)]);
            }
        }
    }
    false
}

pub(super) fn schema_guard(relation: &str, matches_default_schema: bool) -> SqlViewKeyCondition {
    SqlViewKeyCondition::Schema(SqlSchemaQualifiedViewRead {
        relation: relation.to_owned(),
        matches_default_schema,
    })
}

impl Scope {
    pub(super) fn unqualified_null_matches(&self, column: &str) -> RowDependencies {
        let declared = self
            .derived_columns
            .iter()
            .chain(&self.explicit_columns)
            .filter(|(_, columns)| columns.iter().any(|known| known == column))
            .map(|(qualifier, _)| qualifier);
        let joined = self
            .join_outputs
            .iter()
            .filter(|(_, output)| output.exposes(column))
            .map(|(qualifier, _)| qualifier);
        let aliased = self
            .visible_physical_inputs()
            .filter(|input| input.column_aliases.iter().any(|known| known == column))
            .map(|input| &input.qualifier);
        let mut named = declared.chain(joined).chain(aliased).peekable();
        if named.peek().is_some() {
            return named
                .flat_map(|qualifier| self.null_match_dependencies(qualifier, Some(column)))
                .cloned()
                .collect();
        }
        self.visible_physical_inputs()
            .flat_map(|input| {
                let presence = input.column_condition(column, true);
                self.null_match_dependencies(&input.qualifier, Some(column))
                    .cloned()
                    .map(move |dependency| dependency.guarded(std::slice::from_ref(&presence)))
            })
            .chain(
                self.join_outputs
                    .keys()
                    .flat_map(|qualifier| self.null_match_dependencies(qualifier, Some(column)))
                    .cloned(),
            )
            .collect()
    }

    pub(super) fn null_match_dependencies(
        &self,
        qualifier: &str,
        column: Option<&str>,
    ) -> impl Iterator<Item = &super::lateral::RowDependency> {
        self.null_matches
            .get(qualifier)
            .into_iter()
            .flatten()
            .chain(
                self.join_outputs
                    .get(qualifier)
                    .and_then(|output| output.nullable.as_ref())
                    .filter(|output| output.affects(column))
                    .into_iter()
                    .flat_map(|output| &output.dependencies),
            )
    }
}
