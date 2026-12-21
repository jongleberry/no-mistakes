use crate::{
    fx::FxHashMap,
    idents::{ident_key, object_name_key},
};
use sqlparser::ast::{Query, TableFactor};

pub(super) struct Definition {
    pub(super) id: usize,
    name: String,
}

#[derive(Default)]
pub(super) struct Scope {
    definitions: FxHashMap<*const Query, Definition>,
    visible: FxHashMap<String, Vec<Option<usize>>>,
}

impl Scope {
    pub(super) fn enter(&mut self, query: &Query) -> Option<usize> {
        if let Some(with) = &query.with {
            for cte in &with.cte_tables {
                let name = ident_key(&cte.alias.name);
                if with.recursive {
                    // Recursive declarations shadow inherited names but never narrow.
                    self.visible.entry(name).or_default().push(None);
                } else {
                    let id = self.definitions.len();
                    self.definitions
                        .insert(cte.query.as_ref(), Definition { id, name });
                }
            }
        }
        self.definitions
            .get(&std::ptr::from_ref::<Query>(query))
            .map(|definition| definition.id)
    }

    pub(super) fn exit(&mut self, query: &Query) -> Option<usize> {
        if let Some(with) = &query.with {
            for cte in &with.cte_tables {
                let name = ident_key(&cte.alias.name);
                if let Some(stack) = self.visible.get_mut(&name) {
                    stack.pop();
                }
            }
        }
        let definition = self.definitions.get(&std::ptr::from_ref::<Query>(query))?;
        // A nonrecursive CTE becomes visible only after visiting its definition.
        self.visible
            .entry(definition.name.clone())
            .or_default()
            .push(Some(definition.id));
        Some(definition.id)
    }

    pub(super) fn lookup(&self, name: &str) -> Option<usize> {
        self.visible.get(name)?.last().copied().flatten()
    }

    pub(super) fn reference(&self, factor: &TableFactor) -> Option<(usize, String)> {
        let TableFactor::Table {
            name,
            alias,
            args: None,
            ..
        } = factor
        else {
            return None;
        };
        if name.0.len() != 1 {
            return None;
        }
        let name = object_name_key(name);
        self.lookup(&name).map(|id| {
            (
                id,
                alias.as_ref().map_or(name, |alias| ident_key(&alias.name)),
            )
        })
    }

    pub(super) fn len(&self) -> usize {
        self.definitions.len()
    }

    pub(super) fn definition(&self, query: &Query) -> &Definition {
        &self.definitions[&std::ptr::from_ref::<Query>(query)]
    }
}
