use super::super::PhysicalInput;
use super::{RowDependencies, RowDependency, Scope};
use crate::idents::relation_suffix_key;

pub(super) fn collect<'a>(
    scopes: impl Iterator<Item = &'a Scope>,
    qualifier: &str,
    column: Option<&str>,
    candidates: &mut RowDependencies,
) {
    let short = relation_suffix_key(qualifier);
    let mut nearer: Option<&PhysicalInput> = None;
    for scope in scopes {
        if let Some(binding) = scope.bindings.get(qualifier) {
            if let Some(nearer) = nearer {
                candidates.extend(
                    nearer
                        .candidate
                        .map(|index| RowDependency::under_schema(index, qualifier, true)),
                );
                if let Some(index) = binding {
                    candidates.insert(RowDependency::under_schema(*index, qualifier, false));
                    return;
                }
            }
            collect_binding(scope, qualifier, *binding, column, candidates);
            return;
        }
        if nearer.is_none() && short != qualifier {
            nearer = scope
                .physical_inputs
                .iter()
                .find(|input| input.unqualified && input.relation == short);
        }
    }
    candidates.extend(
        nearer
            .and_then(|input| input.candidate)
            .map(RowDependency::from),
    );
}

fn collect_binding(
    scope: &Scope,
    qualifier: &str,
    binding: Option<usize>,
    column: Option<&str>,
    candidates: &mut RowDependencies,
) {
    if let Some(index) = binding {
        candidates.insert(index.into());
    } else if let Some(output) = scope.join_outputs.get(qualifier) {
        candidates.extend(output.column_candidates(column).map(RowDependency::from));
    } else if let Some(columns) = scope.using_aliases.get(qualifier) {
        for (name, sources) in columns.iter() {
            if column.is_none_or(|column| column == name) {
                candidates.extend(
                    sources
                        .iter()
                        .map(|source| RowDependency::from(source.index)),
                );
            }
        }
    }
    if let Some(dependencies) = scope.lateral_outputs.get(qualifier) {
        candidates.extend(dependencies.for_column(column).cloned());
    }
}
