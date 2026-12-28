use super::{BTreeMap, Reader};
use ruff_python_ast::StmtClassDef;
use ruff_text_size::Ranged;
use std::collections::VecDeque;
use std::rc::Rc;

pub(super) type Bindings = BTreeMap<String, String>;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Kind {
    Plain,
    Unknown,
    Unit,
    Async,
}

pub(super) struct Definition<'a> {
    pub node: &'a StmtClassDef,
    pub decorators: Bindings,
    pub assigned: super::declarations::assigned::Assigned,
    pub module: Option<Bindings>,
}

impl Definition<'_> {
    pub fn scope(&self) -> &Bindings {
        self.module.as_ref().unwrap_or(&self.decorators)
    }
}

pub(super) struct Lineage<'a> {
    pub kind: Kind,
    pub order: Vec<Rc<Definition<'a>>>,
}

#[derive(Default)]
pub(super) struct Classes<'a>(BTreeMap<String, Rc<Lineage<'a>>>);

impl<'a> Classes<'a> {
    pub(super) fn assigned_class(
        &self,
        class: &StmtClassDef,
        name: &str,
        unittest: bool,
    ) -> Option<Rc<Lineage<'a>>> {
        self.0
            .get(&key(class))
            .filter(|lineage| !unittest && lineage.collected(name))
            .cloned()
    }

    pub fn define(
        &mut self,
        reader: &Reader<'_>,
        node: &'a StmtClassDef,
        module: Option<&Bindings>,
    ) -> (String, Rc<Lineage<'a>>) {
        let mut parents = Vec::new();
        let mut kind = Kind::Plain;
        for base in node.bases() {
            let name = reader.name(base);
            let parent = if base.is_call_expr() {
                Kind::Unknown
            } else if let Some(local) = self.0.get(&name) {
                parents.push(local.as_ref());
                local.kind
            } else {
                match name.as_str() {
                    "unittest.TestCase" => Kind::Unit,
                    "unittest.IsolatedAsyncioTestCase" => Kind::Async,
                    "" if base.as_name_expr().is_some_and(|n| n.id == "object") => Kind::Plain,
                    _ => Kind::Unknown,
                }
            };
            kind = match (kind, parent) {
                (Kind::Async, _) | (_, Kind::Async) => Kind::Async,
                (Kind::Unit, _) | (_, Kind::Unit) => Kind::Unit,
                (Kind::Unknown, _) | (_, Kind::Unknown) => Kind::Unknown,
                _ => Kind::Plain,
            };
        }
        let mut order = vec![Rc::new(Definition {
            node,
            decorators: reader.imports.clone(),
            assigned: Default::default(),
            module: module.cloned(),
        })];
        merge(&mut order, &parents);
        // Bind by declaration identity so rebinding a name cannot change older bases.
        let key = key(node);
        let lineage = Rc::new(Lineage { kind, order });
        self.0.insert(key.clone(), lineage.clone());
        (key, lineage)
    }
}

// Python C3 lookup: choose the first head that is not in another list's tail.
// A diamond therefore visits a shared ancestor only after both subclasses.
fn merge<'a>(order: &mut Vec<Rc<Definition<'a>>>, parents: &[&Lineage<'a>]) {
    let mut lists: Vec<VecDeque<_>> = parents
        .iter()
        .map(|parent| parent.order.iter().collect())
        .collect();
    lists.push(parents.iter().map(|parent| &parent.order[0]).collect());
    while let Some(next) = lists
        .iter()
        .filter_map(|list| list.front().copied())
        .find(|head| {
            !lists
                .iter()
                .any(|list| list.iter().skip(1).any(|other| Rc::ptr_eq(head, other)))
        })
    {
        order.push(next.clone());
        for list in &mut lists {
            if list.front().is_some_and(|head| Rc::ptr_eq(head, next)) {
                list.pop_front();
            }
        }
    }
}

pub(super) fn key(node: &StmtClassDef) -> String {
    format!("<class {}>", node.start().to_u32())
}
