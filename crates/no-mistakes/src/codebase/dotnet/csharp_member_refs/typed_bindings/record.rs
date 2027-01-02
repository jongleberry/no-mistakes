use super::super::binding_scope::BindingScope;
use super::super::value_shape::value_shape;
use super::{ident, push_binding, push_item, BindingType, TypedBinding, TypedBindings};
use std::cell::OnceCell;
use std::rc::Rc;
use tree_sitter::Node;

impl<'a> TypedBindings<'a> {
    pub(in crate::codebase::dotnet::csharp_member_refs) fn record_pattern(
        &mut self,
        node: Node<'a>,
        source: &'a str,
    ) {
        let (Some(ty), Some(name_node)) = (
            node.child_by_field_name("type"),
            node.child_by_field_name("name"),
        ) else {
            return;
        };
        let name = ident(name_node, source);
        if name.is_empty() {
            return;
        }
        let section = std::iter::successors(node.parent(), |parent| parent.parent())
            .find(|parent| matches!(parent.kind(), "switch_section" | "switch_expression_arm"));
        if let Some(section) = section {
            push_item(
                self,
                name,
                TypedBinding {
                    ty: BindingType::Syntax {
                        ty: Some(ty),
                        value: None,
                        inferred: None,
                    },
                    cached: OnceCell::new(),
                    scope: BindingScope::ready(section.byte_range(), node.end_byte()),
                },
            );
            return;
        }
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
            false,
        );
    }

    pub(in crate::codebase::dotnet::csharp_member_refs) fn record_foreach(
        &mut self,
        node: Node<'a>,
        source: &'a str,
    ) {
        let (Some(name_node), Some(collection), Some(body)) = (
            node.child_by_field_name("left"),
            node.child_by_field_name("right"),
            node.child_by_field_name("body"),
        ) else {
            return;
        };
        let name = ident(name_node, source);
        if name.is_empty() {
            return;
        }
        let ty = node
            .child_by_field_name("type")
            .and_then(|ty_node| self.type_shape(ty_node, source))
            .or_else(|| {
                value_shape(collection, source, self)
                    .and_then(|shape| shape.foreach_element())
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
