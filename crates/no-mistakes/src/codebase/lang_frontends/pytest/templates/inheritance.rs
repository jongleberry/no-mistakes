use super::{deferred::Body, Loader, Paths};
use ruff_python_ast::{Expr, StmtClassDef};
use std::collections::{BTreeSet, VecDeque};

pub(super) struct Class<'a> {
    order: Vec<usize>,
    alternatives: Vec<usize>,
    marks: Vec<String>,
    attributes: Paths,
    methods: Vec<Body<'a>>,
}

impl<'a> Loader<'a> {
    // C3 merges each base's resolution order with the declared base list.
    // Keep definitions separate so an inherited value cannot mask a sibling override.
    fn bases(&self, class: &StmtClassDef) -> Vec<usize> {
        let direct: VecDeque<_> = class
            .arguments
            .iter()
            .flat_map(|args| &args.args)
            .filter_map(|base| match base {
                Expr::Name(name) => self
                    .classes
                    .get(name.id.as_str())
                    .and_then(|ids| ids.last().copied()),
                _ => None,
            })
            .collect();
        let mut lists: Vec<VecDeque<_>> = direct
            .iter()
            .map(|&id| self.definitions[id].order.clone().into())
            .collect();
        lists.push(direct);
        let mut order = Vec::new();
        while let Some(&next) = lists.iter().filter_map(|list| list.front()).find(|id| {
            !lists
                .iter()
                .any(|list| list.iter().skip(1).any(|item| item == *id))
        }) {
            order.push(next);
            for list in &mut lists {
                if list.front() == Some(&next) {
                    list.pop_front();
                }
            }
        }
        order
    }

    pub(super) fn defer_class(
        &mut self,
        class: &StmtClassDef,
        attributes: Paths,
        methods: Vec<Body<'a>>,
    ) {
        let id = self.definitions.len();
        let mut order = vec![id];
        order.extend(self.bases(class));
        self.classes
            .entry(class.name.to_string())
            .or_default()
            .push(id);
        // Distinct definitions can inherit entirely different ancestors.
        // Union their possible orders without building a Cartesian product.
        let choices = &self.classes[class.name.as_str()];
        let alternatives = if choices.len() == 1 {
            vec![id]
        } else {
            let mut reachable = BTreeSet::new();
            let mut pending = choices.clone();
            while let Some(index) = pending.pop() {
                if !reachable.insert(index) {
                    continue;
                }
                let lineage = if index == id {
                    &order
                } else {
                    &self.definitions[index].order
                };
                pending.extend(lineage.iter().skip(1).copied());
                if index != id {
                    pending.extend(self.definitions[index].alternatives.iter().copied());
                }
            }
            reachable.into_iter().collect()
        };
        self.definitions.push(Class {
            order: order.clone(),
            alternatives,
            marks: self.fixture_marks(&class.decorator_list),
            attributes,
            methods,
        });
        let mut attributes = Paths::new();
        let mut methods = Vec::new();
        let mut seen = BTreeSet::new();
        let mut marks = Vec::new();
        for base in order {
            let mut possible = Paths::new();
            let mut provided = BTreeSet::new();
            for &alternative in &self.definitions[base].alternatives {
                let definition = &self.definitions[alternative];
                marks.extend(definition.marks.iter().cloned());
                for method in &definition.methods {
                    match method {
                        Body::Function(f, _) if !seen.contains(f.name.as_str()) => {
                            provided.insert(f.name.as_str());
                            methods.push(method.clone());
                        }
                        Body::Class { .. } if alternative == id => methods.push(method.clone()),
                        _ => {}
                    }
                }
                for (key, paths) in &definition.attributes {
                    possible
                        .entry(key.clone())
                        .or_default()
                        .extend(paths.iter().cloned());
                }
            }
            for (key, paths) in possible {
                attributes.entry(key).or_insert(paths);
            }
            seen.extend(provided);
        }
        for method in &mut methods {
            if let Body::Function(_, defaults) = method {
                self.parametrize(&class.decorator_list, defaults);
            }
        }
        self.deferred.push(Body::Class {
            marks,
            attributes,
            methods,
        });
    }
}
