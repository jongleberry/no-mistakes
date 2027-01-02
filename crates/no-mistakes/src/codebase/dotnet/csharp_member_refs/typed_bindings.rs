use super::super::csharp_type_shape::{type_shape, CSharpTypeShape};
use super::binding_scope::BindingScope;
use super::value_shape::value_shape;
use crate::fx::FxHashMap;
use std::cell::{OnceCell, RefCell};
use std::rc::Rc;
use tree_sitter::Node;

mod record;

#[derive(Debug)]
enum BindingType<'a> {
    Syntax {
        ty: Option<Node<'a>>,
        value: Option<Node<'a>>,
        inferred: Option<Rc<CSharpTypeShape>>,
    },
    Ready(Option<Rc<CSharpTypeShape>>),
}

#[derive(Debug)]
struct TypedBinding<'a> {
    ty: BindingType<'a>,
    cached: OnceCell<Option<Rc<CSharpTypeShape>>>,
    scope: BindingScope<'a>,
}

#[derive(Default)]
pub(super) struct TypedBindings<'a> {
    items: Vec<TypedBinding<'a>>,
    by_name: FxHashMap<&'a str, Vec<usize>>,
    foreaches: Vec<Node<'a>>,
    type_shapes: RefCell<FxHashMap<&'a str, Option<Rc<CSharpTypeShape>>>>,
}

impl<'a> TypedBindings<'a> {
    pub(super) fn resolve(
        &self,
        name: &str,
        position: usize,
        source: &'a str,
    ) -> Option<Option<Rc<CSharpTypeShape>>> {
        let binding = self
            .by_name
            .get(name)
            .into_iter()
            .flatten()
            .map(|index| &self.items[*index])
            .filter(|binding| {
                binding.scope.visible_from() <= position
                    && binding.scope.range().contains(&position)
            })
            .min_by_key(|binding| {
                let scope = binding.scope.range();
                scope.end - scope.start
            })?;
        let ty = binding
            .cached
            .get_or_init(|| match &binding.ty {
                BindingType::Syntax {
                    ty,
                    value,
                    inferred,
                } => ty
                    .and_then(|node| self.type_shape(node, source))
                    .or_else(|| value.and_then(|node| value_shape(node, source, self)))
                    .or_else(|| inferred.clone()),
                BindingType::Ready(ty) => ty.clone(),
            })
            .clone();
        Some(ty)
    }

    pub(super) fn type_shape(
        &self,
        node: Node<'a>,
        source: &'a str,
    ) -> Option<Rc<CSharpTypeShape>> {
        let key = source[node.byte_range()].trim();
        if let Some(shape) = self.type_shapes.borrow().get(key) {
            return shape.clone();
        }
        let shape = type_shape(node, source).map(Rc::new);
        self.type_shapes.borrow_mut().insert(key, shape.clone());
        shape
    }

    pub(super) fn record_declarator(
        &mut self,
        declaration: Node<'a>,
        declarator: Node<'a>,
        explicit: Option<Node<'a>>,
        inferred: Option<&str>,
        source: &'a str,
    ) {
        let Some(name_node) = declarator.child_by_field_name("name") else {
            return;
        };
        let name = ident(name_node, source);
        if name.is_empty() {
            return;
        }
        let mut value_cursor = declarator.walk();
        let initializer = declarator
            .named_children(&mut value_cursor)
            .filter(|child| !child.is_extra())
            .nth(1);
        let value = explicit
            .is_none_or(|ty| source[ty.byte_range()].trim() == "var")
            .then_some(initializer)
            .flatten();
        let member = declaration
            .parent()
            .is_some_and(|parent| parent.kind() == "field_declaration");
        let ty = BindingType::Syntax {
            ty: explicit,
            value,
            inferred: inferred.map(|inferred| Rc::new(shape_name(inferred))),
        };
        push_binding(self, name, ty, declarator, declaration, member);
    }

    pub(super) fn record_typed_name(&mut self, node: Node<'a>, source: &'a str) {
        let (Some(ty), Some(name_node)) = (
            node.child_by_field_name("type"),
            node.child_by_field_name("name"),
        ) else {
            return;
        };
        let name = ident(name_node, source);
        if !name.is_empty() {
            push_binding(
                self,
                name,
                BindingType::Syntax {
                    ty: Some(ty),
                    value: None,
                    inferred: None,
                },
                node,
                node,
                node.kind() == "property_declaration",
            );
        }
    }

    pub(super) fn push_foreach(&mut self, node: Node<'a>) {
        self.foreaches.push(node);
    }

    pub(super) fn finish(&mut self, source: &'a str) {
        let foreaches = std::mem::take(&mut self.foreaches);
        for node in foreaches {
            self.record_foreach(node, source);
        }
    }
}

fn push_binding<'a>(
    bindings: &mut TypedBindings<'a>,
    name: &'a str,
    ty: BindingType<'a>,
    declarator: Node<'a>,
    scope_node: Node<'a>,
    member: bool,
) {
    push_item(
        bindings,
        name,
        TypedBinding {
            ty,
            cached: OnceCell::new(),
            scope: BindingScope::lazy(declarator, scope_node, member),
        },
    );
}

fn push_item<'a>(bindings: &mut TypedBindings<'a>, name: &'a str, binding: TypedBinding<'a>) {
    let index = bindings.items.len();
    bindings.by_name.entry(name).or_default().push(index);
    bindings.items.push(binding);
}

fn shape_name(type_name: &str) -> CSharpTypeShape {
    let type_name = type_name.trim_start_matches("global::");
    let (qualifier, name) = type_name
        .rsplit_once('.')
        .map_or((None, type_name), |(q, n)| (Some(q), n));
    CSharpTypeShape {
        name: name.into(),
        qualifier: qualifier.map(str::to_string),
        arguments: Vec::new(),
        array_rank: 0,
    }
}

pub(super) fn ident<'a>(node: Node<'_>, source: &'a str) -> &'a str {
    source[node.byte_range()].trim_start_matches('@')
}
