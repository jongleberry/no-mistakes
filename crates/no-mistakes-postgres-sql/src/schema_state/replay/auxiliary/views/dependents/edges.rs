use super::super::{BTreeMap, BTreeSet, RelationKey, SchemaState};

struct UnresolvedSource<'a> {
    dependent: &'a RelationKey,
    definition_step: Option<usize>,
    schema: Option<&'a str>,
    creation_path: Option<&'a [String]>,
}

impl UnresolvedSource<'_> {
    fn could_bind(&self, schema: &str, creation_step: Option<usize>) -> bool {
        if matches!((creation_step, self.definition_step), (Some(created), Some(defined)) if created > defined)
        {
            return false;
        }
        match self.schema {
            Some(qualified) => qualified == schema,
            None => self
                .creation_path
                .is_none_or(|path| path.iter().any(|entry| entry == schema)),
        }
    }
}

pub(in crate::schema_state::replay::auxiliary::views) fn dependent_view_keys(
    state: &SchemaState,
    roots: &[RelationKey],
    include_unresolved: bool,
) -> BTreeSet<RelationKey> {
    let mut by_dependency = BTreeMap::<_, Vec<_>>::new();
    let mut by_unresolved_name = BTreeMap::<_, Vec<_>>::new();
    for (key, relation) in &state.relations {
        let Some(view) = &relation.view else {
            continue;
        };
        for dependency in view
            .dependencies
            .iter()
            .chain(&view.regclass_dependencies)
            .chain(&view.row_type_dependencies)
        {
            by_dependency.entry(dependency).or_default().push(key);
        }
        if include_unresolved {
            for source in view.unresolved_relations() {
                by_unresolved_name
                    .entry(source.name.as_str())
                    .or_default()
                    .push(UnresolvedSource {
                        dependent: key,
                        definition_step: relation.provenance.replay_step,
                        schema: source.schema.as_deref(),
                        creation_path: view.unresolved_source_path_for(&source.name),
                    });
            }
        }
    }
    let mut visited = BTreeSet::new();
    let mut queue: Vec<_> = roots.iter().collect();
    while let Some(key) = queue.pop() {
        if visited.insert(key.clone()) {
            if let Some(children) = by_dependency.remove(key) {
                queue.extend(children);
            }
            if let Some(candidates) = by_unresolved_name.get(key.1.as_str()) {
                let creation_step = state
                    .relations
                    .get(key)
                    .and_then(|relation| relation.view.as_ref()?.creation_step);
                queue.extend(
                    candidates
                        .iter()
                        .filter(|source| source.could_bind(&key.0, creation_step))
                        .map(|source| source.dependent),
                );
            }
        }
    }
    visited
}
