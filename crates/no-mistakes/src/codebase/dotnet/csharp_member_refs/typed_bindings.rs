use super::super::csharp_type_shape::{type_shape, CSharpTypeShape};
use super::binding_scope::BindingScope;
use super::value_shape::value_shape;
use crate::fx::FxHashMap;
use std::cell::{OnceCell, RefCell};
use std::rc::Rc;
use tree_sitter::Node;

#[derive(Debug)]
enum BindingType<'a> {
    Syntax {
        ty: Option<Node<'a>>,
        value: Option<Node<'a>>,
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
                BindingType::Syntax { ty, value } => ty
                    .and_then(|node| self.type_shape(node, source))
                    .or_else(|| value.and_then(|node| value_shape(node, source, self))),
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
        let value = declarator.named_children(&mut value_cursor).nth(1);
        let member = declaration
            .parent()
            .is_some_and(|parent| parent.kind() == "field_declaration");
        push_binding(
            self,
            name,
            BindingType::Syntax {
                ty: explicit,
                value,
            },
            declarator,
            declaration,
            member,
        );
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

    fn record_foreach(&mut self, node: Node<'a>, source: &'a str) {
        let mut cursor = node.walk();
        let children: Vec<_> = node.named_children(&mut cursor).collect();
        let [ty_node, name_node, collection, body, ..] = children.as_slice() else {
            return;
        };
        let name = ident(*name_node, source);
        if name.is_empty() {
            return;
        }
        let ty = self.type_shape(*ty_node, source).or_else(|| {
            value_shape(*collection, source, self)
                .and_then(|shape| shape.collection_element())
                .map(Rc::new)
        });
        push_item(
            self,
            name,
            TypedBinding {
                ty: BindingType::Ready(ty),
                cached: OnceCell::new(),
                scope: BindingScope::ready(body.byte_range(), body.start_byte()),
            },
        );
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

pub(super) fn ident<'a>(node: Node<'_>, source: &'a str) -> &'a str {
    source[node.byte_range()].trim_start_matches('@')
}
