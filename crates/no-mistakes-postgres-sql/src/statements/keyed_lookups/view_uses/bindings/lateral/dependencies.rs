use crate::fx::{FxHashMap, FxHashSet};
use crate::statement_facts::{
    SqlSchemaQualifiedViewRead, SqlViewKeyCondition, SqlViewKeyDependencies,
};

pub(in super::super::super) type RowDependencies = FxHashSet<RowDependency>;

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(in super::super::super) struct RowDependency {
    pub(super) index: usize,
    pub(super) conditions: Vec<SqlViewKeyCondition>,
}

impl From<usize> for RowDependency {
    fn from(index: usize) -> Self {
        Self {
            index,
            conditions: Vec::new(),
        }
    }
}

impl RowDependency {
    pub(super) fn under_schema(index: usize, relation: &str, matches_default_schema: bool) -> Self {
        Self {
            index,
            conditions: vec![SqlViewKeyCondition::Schema(SqlSchemaQualifiedViewRead {
                relation: relation.to_owned(),
                matches_default_schema,
            })],
        }
    }

    pub(in super::super) fn guarded(mut self, conditions: &[SqlViewKeyCondition]) -> Self {
        if conditions.is_empty() {
            return self;
        }
        self.conditions.extend_from_slice(conditions);
        self.conditions.sort_unstable();
        self.conditions.dedup();
        self
    }
}

#[derive(Default)]
pub(in super::super) struct LateralDependencies {
    pub(in super::super) all: RowDependencies,
    shared: RowDependencies,
    columns: FxHashMap<String, RowDependencies>,
}

impl LateralDependencies {
    pub(in super::super) fn with_columns(
        shared: RowDependencies,
        columns: FxHashMap<String, RowDependencies>,
    ) -> Self {
        let mut all = shared.clone();
        all.extend(columns.values().flatten().cloned());
        Self {
            all,
            shared,
            columns,
        }
    }

    pub(in super::super) fn whole(all: RowDependencies) -> Self {
        Self {
            shared: all.clone(),
            all,
            ..Self::default()
        }
    }

    pub(in super::super) fn cross_join(scope: &super::Scope, all: RowDependencies) -> Self {
        let mut recorded = FxHashSet::default();
        let mut shared = FxHashSet::default();
        for output in scope.lateral_outputs.values() {
            recorded.extend(output.all.iter().cloned());
            shared.extend(output.shared.iter().cloned());
        }
        shared.extend(all.difference(&recorded).cloned());
        let mut columns = FxHashMap::<String, RowDependencies>::default();
        for (qualifier, labels) in &scope.derived_columns {
            for label in labels {
                let dependencies = columns.entry(label.clone()).or_default();
                if let Some(output) = scope.lateral_outputs.get(qualifier) {
                    dependencies.extend(output.for_column(Some(label)).cloned());
                }
            }
        }
        Self {
            all,
            shared,
            columns,
        }
    }

    pub(in super::super) fn for_column(
        &self,
        column: Option<&str>,
    ) -> impl Iterator<Item = &RowDependency> {
        let specific = column.and_then(|column| self.columns.get(column));
        let common = if specific.is_some() {
            &self.shared
        } else {
            &self.all
        };
        common.iter().chain(specific.into_iter().flatten())
    }

    pub(in super::super) fn independence(
        &self,
        column: &str,
        index: usize,
    ) -> Option<SqlViewKeyDependencies> {
        let mut conditions = Vec::new();
        for dependency in self
            .for_column(Some(column))
            .filter(|dependency| dependency.index == index)
        {
            if dependency.conditions.is_empty() {
                return None;
            }
            conditions.push(dependency.conditions.clone());
        }
        conditions.sort_unstable();
        conditions.dedup();
        Some(conditions)
    }
}
