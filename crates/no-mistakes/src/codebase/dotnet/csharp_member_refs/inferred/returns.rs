use super::super::initializer::{is_completed_task, possible::arguments};
use super::{clean_ident, generic_return, value_type, Factories, Node, Visibility};

impl Factories<'_> {
    pub(in super::super) fn record_return(
        &self,
        method: Node<'_>,
        awaited: bool,
        owner: usize,
        source: &str,
        member: &str,
        visibility: &mut Visibility,
    ) {
        if awaited && is_completed_task(method, source) {
            visibility.inferred.extend(
                arguments(method, source)
                    .into_iter()
                    .map(|ty| (ty, member.into())),
            );
            return;
        }
        let call = method;
        let method = if method
            .child_by_field_name("expression")
            .is_some_and(|q| q.kind() == "this")
        {
            method.child_by_field_name("name").unwrap_or(method)
        } else {
            method
        };
        if method.kind() == "member_access_expression" {
            if let (Some(qualifier), Some(name)) = (
                method.child_by_field_name("expression"),
                method.child_by_field_name("name"),
            ) {
                if qualifier.kind() == "identifier" {
                    visibility.factory_reads.push((
                        clean_ident(qualifier, source),
                        clean_ident(method_name(name), source),
                        awaited,
                        member.into(),
                        arguments(call, source),
                    ));
                }
            }
            return;
        }
        if let Some(part) = visibility.parts.get(&owner) {
            visibility.factory_reads.push((
                part.clone(),
                clean_ident(method_name(method), source),
                awaited,
                member.into(),
                arguments(call, source),
            ));
        }
        for ty in self
            .methods
            .get(&(owner, &source[method_name(method).byte_range()]))
            .into_iter()
            .flatten()
        {
            if let Some(name) = value_type(*ty, source, awaited) {
                if generic_return(*ty, &name, source) {
                    visibility.inferred.extend(
                        arguments(call, source)
                            .into_iter()
                            .map(|ty| (ty, member.into())),
                    );
                } else {
                    visibility.inferred.insert((name, member.into()));
                }
            }
        }
    }
}

fn method_name(node: Node<'_>) -> Node<'_> {
    if node.kind() == "generic_name" {
        node.named_child(0).unwrap_or(node)
    } else {
        node
    }
}
