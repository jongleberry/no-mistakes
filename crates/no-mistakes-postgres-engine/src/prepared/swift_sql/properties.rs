use super::super::assignment_type::merge_annotation;
use super::{
    exprs::resolve_binding,
    types::{Binding, ImportScope, Scope},
    walk::Collector,
};
use tree_sitter::Node;
impl Collector<'_> {
    pub(super) fn walk_property_decl(
        &mut self,
        node: Node<'_>,
        imports: &ImportScope,
        scope: &mut Scope,
    ) {
        self.walk_children(node, imports, scope);
        let mut bindings: Vec<(Node<'_>, Option<&str>, Option<Node<'_>>)> = Vec::new();
        for index in 0..node.child_count() {
            let Some(child) = node.child(index) else {
                continue;
            };
            if child.kind() == "pattern" {
                bindings.push((child, None, None));
                continue;
            }
            let Some((_, declared_type, value)) = bindings.last_mut() else {
                continue;
            };
            if child.kind() == "type_annotation" {
                *declared_type = self
                    .state
                    .source
                    .get(child.byte_range())
                    .map(|raw| raw.trim_start_matches(':').trim());
            } else if child.is_named() && node.field_name_for_child(index) == Some("value") {
                *value = Some(child);
            }
        }
        let immutable = node.named_children(&mut node.walk()).any(|n| {
            n.kind() == "value_binding_pattern"
                && self.state.source.get(n.byte_range()) == Some("let")
        });
        for (pattern, declared_type, value) in bindings {
            let binding =
                value.and_then(|expr| resolve_binding(expr, self.state.source, imports, scope));
            let binding = match declared_type {
                Some(raw) => merge_annotation(binding, Some(raw), imports),
                None => binding,
            };
            let binding = binding.or_else(|| declared_type.map(|_| Binding::Declared));
            let name = super::scope::pattern_ident(pattern, self.state.source);
            let static_type = declared_type.map(|raw| raw.trim().to_owned());
            self.set_binding(name, binding, static_type, scope);
            if let Some(entry) = name.and_then(|id| scope.get_mut(id)) {
                entry.immutable = immutable;
            }
        }
    }
}
