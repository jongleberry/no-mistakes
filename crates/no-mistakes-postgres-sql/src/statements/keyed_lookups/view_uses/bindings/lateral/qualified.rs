use super::Scope;
use crate::fx::FxHashSet;
use crate::idents::relation_suffix_key;

pub(super) fn collect<'a>(
    scopes: impl Iterator<Item = &'a Scope> + Clone,
    qualifier: &str,
    column: Option<&str>,
    candidates: &mut FxHashSet<usize>,
) {
    let Some(scope) = scopes
        .clone()
        .find(|scope| scope.bindings.contains_key(qualifier))
    else {
        let short = relation_suffix_key(qualifier);
        if short != qualifier {
            let input = scopes
                .flat_map(|scope| &scope.physical_inputs)
                .find(|input| input.unqualified && input.relation == short);
            candidates.extend(input.and_then(|input| input.candidate));
        }
        return;
    };
    if let Some(index) = scope.bindings[qualifier] {
        candidates.insert(index);
    } else if let Some(output) = scope.join_outputs.get(qualifier) {
        candidates.extend(output.candidates.iter().copied());
    } else if let Some(columns) = scope.using_aliases.get(qualifier) {
        for (name, sources) in columns.iter() {
            if column.is_none_or(|column| column == name) {
                candidates.extend(sources.iter().map(|source| source.index));
            }
        }
    }
    if let Some(dependencies) = scope.lateral_outputs.get(qualifier) {
        candidates.extend(dependencies.for_column(column));
    }
}
