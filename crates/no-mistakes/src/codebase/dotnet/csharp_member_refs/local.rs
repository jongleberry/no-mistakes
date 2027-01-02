use super::{extract_type_name, initializer, BTreeSet};
use super::{
    inferred::Factories,
    initializer::{value_type, Candidate},
    typed_bindings::{ident, TypedBindings},
    Node, Visibility,
};
pub(super) struct Follow<'a, 'b> {
    scope: Node<'a>,
    pub(super) owner: usize,
    pub(super) source: &'b str,
    pub(super) member: &'b str,
    pub(super) visibility: &'b mut Visibility,
    pub(super) inferred: bool,
    pending: Vec<(Node<'a>, bool)>,
}

impl<'a> Factories<'a> {
    pub(super) fn alias_refs(
        &self,
        expr: Node<'a>,
        source: &str,
        member: &str,
        refs: &mut BTreeSet<(String, String)>,
    ) {
        if expr.kind() != "identifier" {
            return;
        }
        if let Some(bindings) = self
            .aliases
            .get(source[expr.byte_range()].trim_start_matches('@'))
        {
            for (binding, ty) in bindings {
                if in_scope(*binding, expr) {
                    refs.insert((ty.clone(), member.into()));
                }
            }
        }
    }

    pub(super) fn follow(
        &self,
        expr: Node<'a>,
        scope: Node<'a>,
        owner: usize,
        source: &str,
        member: &str,
        visibility: &mut Visibility,
    ) -> bool {
        let mut ctx = Follow {
            scope,
            owner,
            source,
            member,
            visibility,
            inferred: false,
            pending: vec![(expr, false)],
        };
        let mut seen = crate::fx::FxHashSet::default();
        while let Some((read, outer_await)) = ctx.pending.pop() {
            if !seen.insert((read.id(), outer_await)) {
                continue;
            }
            let key = &ctx.source[read.byte_range()];
            for (binding, candidate) in self.locals.get(key).into_iter().flatten() {
                if !visible(*binding, read, ctx.scope) {
                    continue;
                }
                self.apply_candidate(candidate, outer_await, &mut ctx);
            }
        }
        ctx.inferred
    }

    pub(super) fn apply_candidate(
        &self,
        candidate: &Candidate<'a>,
        outer_await: bool,
        ctx: &mut Follow<'a, '_>,
    ) {
        match candidate {
            Candidate::Branch(ty) => {
                if ty != "dynamic" {
                    ctx.inferred = true;
                    ctx.visibility
                        .inferred
                        .insert((ty.clone(), ctx.member.into()));
                }
            }
            Candidate::Factory(method, awaited) => {
                self.record_return(*method, outer_await || *awaited, ctx);
            }
            Candidate::Local(node, awaited) => {
                for (binding, ty) in self
                    .declared
                    .get(&ctx.source[node.byte_range()])
                    .into_iter()
                    .flatten()
                {
                    if visible(*binding, *node, ctx.scope) {
                        if let Some(ty) = value_type(*ty, ctx.source, outer_await || *awaited) {
                            if ty != "dynamic" {
                                ctx.inferred = true;
                                ctx.visibility.inferred.insert((ty, ctx.member.into()));
                            }
                        }
                    }
                }
                ctx.pending.push((*node, outer_await || *awaited));
            }
        }
    }
}
fn visible(binding: Node<'_>, read: Node<'_>, scope: Node<'_>) -> bool {
    if !scope.byte_range().contains(&binding.start_byte()) {
        return false;
    }
    in_scope(binding, read)
}
fn in_scope(binding: Node<'_>, read: Node<'_>) -> bool {
    if binding.end_byte() > read.start_byte() {
        return false;
    }
    let mut cursor = binding;
    while let Some(parent) = cursor.parent() {
        if matches!(parent.kind(), "block" | "compilation_unit") {
            return parent.byte_range().contains(&read.start_byte());
        }
        cursor = parent;
    }
    false
}

pub(super) fn record_var_decl<'a>(
    node: Node<'a>,
    source: &'a str,
    visibility: &mut Visibility,
    factories: &mut Factories<'a>,
    typed_bindings: &mut TypedBindings<'a>,
) {
    let explicit_node = node.child_by_field_name("type");
    let explicit_type = explicit_node.and_then(|n| extract_type_name(n, source).map(|ty| (n, ty)));
    let mut cursor = node.walk();
    for child in node.named_children(&mut cursor) {
        if child.kind() != "variable_declarator" {
            continue;
        }
        let Some(name_node) = child.child_by_field_name("name") else {
            continue;
        };
        let name = ident(name_node, source);
        if name.is_empty() {
            continue;
        }
        if let Some((decl, ty)) = &explicit_type {
            typed_bindings.record_declarator(node, child, explicit_node, None, source);
            factories.declaration(child, &source[name_node.byte_range()], *decl);
            super::inferred::field(node, name, ty, visibility);
        } else {
            let values = initializer::values(child, source);
            let inferred = if values.candidates.is_empty() && values.types.len() == 1 {
                values.types.iter().next().map(String::as_str)
            } else {
                None
            };
            typed_bindings.record_declarator(node, child, explicit_node, inferred, source);
            factories.constructions.bind(child, source, name);
            let mut candidates = values.candidates;
            candidates.extend(
                values
                    .types
                    .iter()
                    .cloned()
                    .map(initializer::Candidate::Branch),
            );
            factories.initializer(child, &source[name_node.byte_range()], candidates);
            if values.parameter_alias {
                factories
                    .aliases
                    .entry(name)
                    .or_default()
                    .extend(values.types.into_iter().map(|ty| (child, ty)));
            }
        }
    }
}
