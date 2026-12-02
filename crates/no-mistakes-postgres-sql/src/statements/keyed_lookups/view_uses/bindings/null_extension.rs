use super::{input::Operand, lateral::RowDependencies, Scope};
use crate::fx::FxHashSet;
use crate::idents::relation_suffix_key;
use crate::statement_facts::{
    SqlSchemaQualifiedViewRead, SqlViewKeyCondition, SqlViewKeyDependencies, SqlViewValuesWidth,
};
use sqlparser::ast::JoinOperator;

pub(super) struct NullExtension {
    preceding: FxHashSet<String>,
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

#[derive(Clone)]
pub(super) struct NullableJoinOutput {
    preserved: FxHashSet<String>,
    dependencies: RowDependencies,
}

impl NullableJoinOutput {
    pub(super) fn from_scope(
        scope: &Scope,
        renamed: bool,
        width: &SqlViewValuesWidth,
    ) -> Option<Self> {
        let nested = scope
            .join_outputs
            .values()
            .filter_map(|output| output.nullable.as_ref());
        let dependencies = scope
            .null_matches
            .values()
            .chain(nested.clone().map(|output| &output.dependencies))
            .flatten()
            .cloned()
            .collect();
        if scope.null_extended.is_empty() && nested.count() == 0 {
            return None;
        }
        let preserved = preserved_columns(scope, renamed, width);
        Some(Self {
            preserved,
            dependencies,
        })
    }

    fn affects(&self, column: Option<&str>) -> bool {
        column.is_none_or(|column| !self.preserved.contains(column))
    }
}

fn preserved_columns(
    scope: &Scope,
    renamed: bool,
    width: &SqlViewValuesWidth,
) -> FxHashSet<String> {
    if renamed
        || width.unknown
        || !width.relations.is_empty()
        || scope.join_outputs.values().any(|output| output.renamed)
    {
        return FxHashSet::default();
    }
    let derived = scope
        .derived_columns
        .iter()
        .filter(|(qualifier, _)| !scope.null_extended.contains(*qualifier))
        .flat_map(|(_, columns)| columns);
    let joined = scope
        .join_outputs
        .iter()
        .filter(|(qualifier, _)| !scope.null_extended.contains(*qualifier))
        .flat_map(|(_, output)| {
            output
                .nullable
                .as_ref()
                .map_or(&output.known_columns, |nullable| &nullable.preserved)
        });
    derived.chain(joined).cloned().collect()
}

impl Scope {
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
