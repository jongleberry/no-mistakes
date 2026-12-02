use super::super::{null_extension::schema_guard, PhysicalInput};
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
    let mut nearer: Option<(&Scope, &PhysicalInput)> = None;
    for scope in scopes {
        if let Some(binding) = scope.bindings.get(qualifier) {
            if let Some((near_scope, input)) = nearer {
                let mut near = RowDependencies::default();
                collect_binding(
                    near_scope,
                    &input.qualifier,
                    input.candidate,
                    column,
                    &mut near,
                );
                let mut exact = RowDependencies::default();
                collect_binding(scope, qualifier, *binding, column, &mut exact);
                let near_guard = [schema_guard(qualifier, true)];
                let exact_guard = [schema_guard(qualifier, false)];
                candidates.extend(near.into_iter().map(|dep| dep.guarded(&near_guard)));
                candidates.extend(exact.into_iter().map(|dep| dep.guarded(&exact_guard)));
            } else {
                collect_binding(scope, qualifier, *binding, column, candidates);
            }
            return;
        }
        if nearer.is_none() && short != qualifier {
            nearer = scope
                .physical_inputs
                .iter()
                .find(|input| input.unqualified && input.relation == short)
                .map(|input| (scope, input));
        }
    }
    if let Some((scope, input)) = nearer {
        collect_binding(scope, &input.qualifier, input.candidate, column, candidates);
    }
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
                        .filter(|source| !source.requires_catalog())
                        .map(|source| {
                            let presence = source.column_presence(name);
                            RowDependency::from(source.index).guarded(presence.as_slice())
                        }),
                );
            }
        }
    }
    if let Some(dependencies) = scope.lateral_outputs.get(qualifier) {
        candidates.extend(dependencies.for_column(column).cloned());
    }
    candidates.extend(scope.null_match_dependencies(qualifier, column).cloned());
}
