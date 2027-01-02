use super::{clean_ident, extract_type_name, initializer, BTreeSet, HashMap};
use super::{
    inferred::Factories,
    initializer::{value_type, Candidate},
    Node, Visibility,
};
pub(super) struct Follow<'a, 'b> {
    scope: Node<'a>,
    pub(super) owner: usize,
    pub(super) source: &'b str,
    pub(super) member: &'b str,
    pub(super) visibility: &'b mut Visibility,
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
    ) {
        let mut ctx = Follow {
            scope,
            owner,
            source,
            member,
            visibility,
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
    }

    pub(super) fn apply_candidate(
        &self,
        candidate: &Candidate<'a>,
        outer_await: bool,
        ctx: &mut Follow<'a, '_>,
    ) {
        match candidate {
            Candidate::Branch(ty) => {
                ctx.visibility
                    .inferred
                    .insert((ty.clone(), ctx.member.into()));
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
                            ctx.visibility.inferred.insert((ty, ctx.member.into()));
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
    bindings: &mut HashMap<String, BTreeSet<String>>,
    visibility: &mut Visibility,
    factories: &mut Factories<'a>,
) {
    let explicit_type = node
        .child_by_field_name("type")
        .and_then(|n| extract_type_name(n, source).map(|ty| (n, ty)));
    let mut cursor = node.walk();
    for child in node.named_children(&mut cursor) {
        if child.kind() != "variable_declarator" {
            continue;
        }
        let Some(name_node) = child.child_by_field_name("name") else {
            continue;
        };
        let name = clean_ident(name_node, source);
        if name.is_empty() {
            continue;
        }
        if let Some((decl, ty)) = &explicit_type {
            factories.declaration(child, &source[name_node.byte_range()], *decl);
            super::inferred::field(node, *decl, &name, ty, source, visibility);
            bindings.entry(name).or_default().insert(ty.clone());
        } else {
            factories.constructions.bind(child, source, &name);
            let values = initializer::values(child, source);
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
            } else if !values.types.is_empty() {
                bindings.entry(name).or_default().extend(values.types);
            }
        }
    }
}
