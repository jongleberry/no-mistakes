use super::{clean_ident, extract_type_name, BTreeSet, Node, Visibility};
use crate::fx::FxHashMap;

// A constructor in a var initializer is weak evidence about the local's
// type. Use it only to veto deletion. Wrap(new A()) can return B, so the
// argument alone cannot identify a caller of A.
#[derive(Default)]
pub(super) struct Constructions(FxHashMap<String, BTreeSet<String>>);

impl Constructions {
    pub(super) fn bind(&mut self, binding: Node<'_>, source: &str, name: &str) {
        let mut pending = vec![binding];
        while let Some(node) = pending.pop() {
            if node.kind() == "object_creation_expression" {
                if let Some(ty) = node
                    .child_by_field_name("type")
                    .and_then(|n| extract_type_name(n, source))
                {
                    self.0.entry(name.into()).or_default().insert(ty);
                    return;
                }
            }
            let start = pending.len();
            pending.extend(node.named_children(&mut node.walk()));
            pending[start..].reverse();
        }
    }

    pub(super) fn retain(
        &self,
        expr: Node<'_>,
        source: &str,
        member: &str,
        visibility: &mut Visibility,
    ) {
        let name = match expr.kind() {
            "identifier" => Some(expr),
            "member_access_expression" => expr.child_by_field_name("name"),
            _ => None,
        };
        if let Some(types) = name.and_then(|node| self.0.get(&clean_ident(node, source))) {
            visibility
                .retained
                .extend(types.iter().map(|ty| (ty.clone(), member.to_owned())));
        }
    }
}
