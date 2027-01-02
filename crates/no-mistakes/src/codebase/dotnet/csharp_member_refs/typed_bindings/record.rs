use super::super::binding_scope::BindingScope;
use super::super::value_shape::value_shape;
use super::{ident, push_item, BindingType, TypedBinding, TypedBindings};
use crate::codebase::dotnet::csharp_type_shape::CSharpTypeShape;
use std::cell::OnceCell;
use std::ops::Range;
use std::rc::Rc;
use tree_sitter::Node;

impl<'a> TypedBindings<'a> {
    pub(in crate::codebase::dotnet::csharp_member_refs) fn record_query(
        &mut self,
        query: Node<'a>,
        source: &'a str,
    ) {
        // A query continuation starts a new scope. Walk backwards so each
        // binding knows its end without scanning the remaining clauses again.
        let mut end = query.end_byte();
        for i in (0..query.child_count() as u32).rev() {
            let Some(clause) = query.child(i) else {
                continue;
            };
            if clause.kind() == "into" {
                end = clause.start_byte();
                continue;
            }
            let Some(ty) = clause.child_by_field_name("type") else {
                continue;
            };
            let Some((name, range)) = range_variable(clause, ty, end) else {
                continue;
            };
            let shape = self.type_shape(ty, source);
            self.record_range(ident(name, source), shape, range);
        }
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
        self.record_range(name, ty, body.byte_range());
    }

    fn record_range(
        &mut self,
        name: &'a str,
        ty: Option<Rc<CSharpTypeShape>>,
        range: Range<usize>,
    ) {
        let start = range.start;
        push_item(
            self,
            name,
            TypedBinding {
                ty: BindingType::Ready(ty),
                cached: OnceCell::new(),
                scope: BindingScope::ready(range, start),
            },
        );
    }
}

fn range_variable<'a>(
    clause: Node<'a>,
    ty: Node<'a>,
    mut end: usize,
) -> Option<(Node<'a>, Range<usize>)> {
    match clause.kind() {
        "from_clause" => Some((clause.child_by_field_name("name")?, clause.end_byte()..end)),
        "join_clause" => {
            // The grammar leaves the join identifier unnamed. It is in scope
            // on the right of equals and, unless grouped, in later clauses.
            let mut cursor = clause.walk();
            let mut children = clause.children(&mut cursor);
            let name =
                children.find(|n| n.kind() == "identifier" && n.start_byte() >= ty.end_byte())?;
            let start = children.find(|n| n.kind() == "equals")?.end_byte();
            if let Some(group) = children.find(|n| n.kind() == "join_into_clause") {
                end = group.start_byte();
            }
            Some((name, start..end))
        }
        _ => None,
    }
}
