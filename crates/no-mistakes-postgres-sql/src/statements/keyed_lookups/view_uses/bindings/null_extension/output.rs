use super::{FxHashSet, RowDependencies, Scope};
use crate::idents::ident_key;
use crate::statement_facts::SqlViewValuesWidth;
use sqlparser::ast::TableAlias;

#[derive(Clone)]
pub(in super::super) struct NullableJoinOutput {
    preserved: FxHashSet<String>,
    pub(super) dependencies: RowDependencies,
}

impl NullableJoinOutput {
    pub(in super::super) fn from_scope(
        scope: &Scope,
        alias: &TableAlias,
        ordered_columns: Option<&[String]>,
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
        let preserved = if alias.columns.is_empty() {
            preserved_columns(scope, width)
        } else if let Some(columns) =
            ordered_columns.filter(|columns| alias.columns.len() <= columns.len())
        {
            renamed_preserved_columns(columns, alias, &preserved_columns(scope, width))
        } else {
            FxHashSet::default()
        };
        Some(Self {
            preserved,
            dependencies,
        })
    }

    pub(super) fn affects(&self, column: Option<&str>) -> bool {
        column.is_none_or(|column| !self.preserved.contains(column))
    }
}

fn preserved_columns(scope: &Scope, width: &SqlViewValuesWidth) -> FxHashSet<String> {
    let known_merged_inputs = scope.merged_column_layout
        && scope.inputs == scope.known_inputs + scope.join_outputs.len()
        && scope.known_inputs == scope.derived_columns.len()
        && scope
            .join_outputs
            .values()
            .all(|output| !output.values_width.unknown);
    if width.unknown && !known_merged_inputs
        || !width.relations.is_empty()
        || scope
            .join_outputs
            .values()
            .any(|output| output.renamed && output.known_columns.is_empty())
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

fn renamed_preserved_columns(
    columns: &[String],
    alias: &TableAlias,
    preserved: &FxHashSet<String>,
) -> FxHashSet<String> {
    let mut duplicate = FxHashSet::default();
    let mut visited = FxHashSet::default();
    for column in columns {
        if !visited.insert(column) {
            duplicate.insert(column);
        }
    }
    columns
        .iter()
        .enumerate()
        .filter(|(_, column)| preserved.contains(*column) && !duplicate.contains(*column))
        .map(|(position, column)| {
            alias
                .columns
                .get(position)
                .map_or_else(|| column.clone(), |alias| ident_key(&alias.name))
        })
        .collect()
}
