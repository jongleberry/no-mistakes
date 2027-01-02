use super::super::extract_type_name;
use super::super::initializer::{
    completed_task_arg, expr_values, generic_argument, is_completed_task, possible::arguments,
};
use super::super::local::Follow;
use super::{clean_ident, generic_return, value_type, Factories, Node};

impl<'a> Factories<'a> {
    pub(in super::super) fn record_return(
        &self,
        method: Node<'a>,
        awaited: bool,
        ctx: &mut Follow<'a, '_>,
    ) {
        if awaited && is_completed_task(method, ctx.source) {
            if let Some(ty) = method
                .child_by_field_name("name")
                .and_then(generic_argument)
            {
                if let Some(name) = extract_type_name(ty, ctx.source) {
                    ctx.inferred = true;
                    ctx.visibility.inferred.insert((name, ctx.member.into()));
                }
            } else {
                let values = expr_values(method.parent().and_then(completed_task_arg), ctx.source);
                for ty in values.types {
                    ctx.inferred = true;
                    ctx.visibility.inferred.insert((ty, ctx.member.into()));
                }
                for candidate in values.candidates {
                    self.apply_candidate(&candidate, false, ctx);
                }
            }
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
                if let Some(owner) = static_qualifier(qualifier, ctx.source) {
                    ctx.visibility.factory_reads.push((
                        owner,
                        clean_ident(method_name(name), ctx.source),
                        awaited,
                        ctx.member.into(),
                        arguments(call, ctx.source),
                    ));
                }
            }
            return;
        }
        if let Some(part) = ctx.visibility.parts.get(&ctx.owner) {
            ctx.visibility.factory_reads.push((
                part.clone(),
                clean_ident(method_name(method), ctx.source),
                awaited,
                ctx.member.into(),
                arguments(call, ctx.source),
            ));
        }
        for ty in self
            .methods
            .get(&(ctx.owner, &ctx.source[method_name(method).byte_range()]))
            .into_iter()
            .flatten()
        {
            if let Some(name) = value_type(*ty, ctx.source, awaited) {
                if generic_return(*ty, &name, ctx.source) {
                    let arguments = arguments(call, ctx.source);
                    ctx.inferred |= !arguments.is_empty();
                    ctx.visibility
                        .inferred
                        .extend(arguments.into_iter().map(|ty| (ty, ctx.member.into())));
                } else if name != "dynamic" {
                    ctx.inferred = true;
                    ctx.visibility.inferred.insert((name, ctx.member.into()));
                }
            }
        }
    }
}

fn static_qualifier(node: Node<'_>, source: &str) -> Option<String> {
    let leaf = match node.kind() {
        "identifier" | "generic_name" => node,
        "member_access_expression" | "alias_qualified_name" => node.child_by_field_name("name")?,
        _ => return None,
    };
    let mut cur = node;
    while cur.kind() == "member_access_expression" {
        cur = cur.child_by_field_name("expression")?;
    }
    matches!(
        cur.kind(),
        "identifier" | "generic_name" | "alias_qualified_name"
    )
    .then(|| clean_ident(method_name(leaf), source))
    .filter(|name| !name.is_empty())
}

fn method_name(node: Node<'_>) -> Node<'_> {
    if node.kind() == "generic_name" {
        node.named_child(0).unwrap_or(node)
    } else {
        node
    }
}
