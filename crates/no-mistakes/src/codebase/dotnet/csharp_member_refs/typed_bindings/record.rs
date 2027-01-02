use super::super::binding_scope::BindingScope;
use super::super::value_shape::value_shape;
use super::{ident, push_item, BindingType, TypedBinding, TypedBindings};
use std::cell::OnceCell;
use std::rc::Rc;
use tree_sitter::Node;

impl<'a> TypedBindings<'a> {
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
