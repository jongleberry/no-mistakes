use super::super::PhysicalInput;
use super::{References, RowDependencies, RowDependency, Scope};
use crate::idents::relation_suffix_key;

impl References<'_> {
    pub(super) fn qualified(&mut self, qualifier: &str, column: Option<&str>) {
        if self.nested.contains(qualifier) {
            return;
        }
        let scopes = std::iter::once(self.prefix)
            .chain(self.ancestors.iter().rev())
            .chain(self.outer.iter().rev());
        let guards = self.nested.missing_qualifier(qualifier);
        if guards.is_empty() {
            collect(scopes, qualifier, column, &mut self.candidates);
        } else {
            let mut dependencies = RowDependencies::default();
            collect(scopes, qualifier, column, &mut dependencies);
            self.candidates
                .extend(dependencies.into_iter().map(|dep| dep.guarded(&guards)));
        }
    }
}

fn collect<'a>(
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
