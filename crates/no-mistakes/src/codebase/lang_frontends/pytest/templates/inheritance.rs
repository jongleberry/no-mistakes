use super::{deferred::Body, Loader, Paths};
use ruff_python_ast::{Expr, StmtClassDef};
use std::collections::{BTreeSet, VecDeque};

pub(super) struct Class<'a> {
    order: Vec<usize>,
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
                Expr::Name(name) => self.classes.get(name.id.as_str()).copied(),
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
        self.classes.insert(class.name.to_string(), id);
        self.definitions.push(Class {
            order: order.clone(),
            marks: self.fixture_marks(&class.decorator_list),
            attributes,
            methods,
        });
        let mut attributes = Paths::new();
        let mut methods = Vec::new();
        let mut seen = BTreeSet::new();
        let mut marks = Vec::new();
        for base in order {
            marks.extend(self.definitions[base].marks.iter().cloned());
            let definition = &self.definitions[base];
            for (key, paths) in &definition.attributes {
                attributes
                    .entry(key.clone())
                    .or_insert_with(|| paths.clone());
            }
            for method in &definition.methods {
                let include = match method {
                    Body::Function(function, _) => seen.insert(function.name.as_str()),
                    Body::Class { .. } => base == id,
                };
                if include {
                    methods.push(method.clone());
                }
            }
        }
        self.deferred.push(Body::Class {
            marks,
            attributes,
            methods,
        });
    }
}
