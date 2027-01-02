use super::super::extract_model::{JobOptionEvidence, ProducerBinding};
use super::super::extract_visitor::QueueVisitor;
use super::site::{member_string, note_add, push_site};
use super::walk::read_member;
use crate::namespace_lookup::NamespaceLookup;
use oxc_ast::ast::{ArrayExpressionElement, CallExpression, Expression, ObjectExpression};
use oxc_span::GetSpan;

pub(crate) fn note_call<'a>(visitor: &mut QueueVisitor<'a>, call: &CallExpression<'a>) {
    let Expression::StaticMemberExpression(member) = call.callee.get_inner_expression() else {
        return;
    };
    // Looking a receiver up indexes every binding, so skip other calls first.
    let method = member.property.name.as_str();
    match method {
        "add" | "addBulk" | "upsertJobScheduler" => {}
        _ => return,
    }
    let at = call.span.start;
    if visitor.facts.returned.is_body(at) {
        if call.arguments.len() > 2 {
            note_add(visitor, call, None);
        }
        return;
    }
    let binding = match (visitor.requires.resolve(&member.object), &member.object) {
        (None, _) if method == "upsertJobScheduler" && !visitor.has_queue_evidence() => return,
        (Some(load), expr) => {
            let Some(binding) = visitor.required_receiver(expr, load, Some(at)) else {
                return;
            };
            binding
        }
        (_, Expression::Identifier(id)) => visitor.identifier_receiver(id, &member.object, at),
        (_, other) if method == "upsertJobScheduler" && visitor.imported_factory_result(other) => {
            ProducerBinding::Unknown
        }
        (_, other) => {
            use no_mistakes_ts_facts::ast::namespace_path::{receiver, COMPUTED};
            let path = receiver(other);
            let binding = visitor.policy_receiver(other, at);
            if visitor.check_namespace_policy(binding.as_ref())
                || path.as_ref().is_some_and(|(_, _, p)| p.contains(COMPUTED))
            {
                let lookup =
                    NamespaceLookup::computed(path.as_ref().is_some_and(|(_, _, p)| p == COMPUTED));
                let named = path
                    .filter(|(root, _, _)| visitor.object_bindings.lookup(root, at).is_none())
                    .and_then(|(root, _, _)| visitor.facts.imports.iter().find(|i| i.local == root))
                    .map(|i| (i.source.clone(), NamespaceLookup::Named(i.imported.clone())));
                if let Some((source, imported)) = named.or_else(|| {
                    visitor
                        .uncertain_namespace(other, at)
                        .map(|source| (source, lookup))
                }) {
                    let line = crate::source::line_number(visitor.source, at);
                    let calls = &mut visitor.facts.forwarding.namespace_calls;
                    calls.push((line, source, imported));
                }
            }
            let Some(binding) = binding else { return };
            binding
        }
    };
    match method {
        "add"
            if matches!(
                binding,
                ProducerBinding::Local(at) if visitor.flow_bindings.contains(&at)
            ) =>
        {
            super::flow::note_flow(visitor, call);
        }
        "add" => note_add(visitor, call, Some(binding)),
        "addBulk" => note_bulk(visitor, call, binding),
        _ => super::flow::note_scheduler(visitor, call, binding),
    }
}

fn note_bulk(visitor: &mut QueueVisitor<'_>, call: &CallExpression<'_>, binding: ProducerBinding) {
    let Some(Expression::ArrayExpression(array)) = call
        .arguments
        .first()
        .and_then(oxc_ast::ast::Argument::as_expression)
        .map(Expression::get_inner_expression)
    else {
        push_site(
            visitor,
            call.span().start,
            Some(binding),
            None,
            None,
            JobOptionEvidence::open(),
        );
        return;
    };
    for element in &array.elements {
        match element {
            ArrayExpressionElement::ObjectExpression(object) => {
                note_bulk_item(visitor, object, binding.clone());
            }
            ArrayExpressionElement::SpreadElement(spread) => push_site(
                visitor,
                spread.span().start,
                Some(binding.clone()),
                None,
                None,
                JobOptionEvidence::open(),
            ),
            _ => push_site(
                visitor,
                element.span().start,
                Some(binding.clone()),
                None,
                None,
                JobOptionEvidence::open(),
            ),
        }
    }
}

fn note_bulk_item(
    visitor: &mut QueueVisitor<'_>,
    object: &ObjectExpression<'_>,
    binding: ProducerBinding,
) {
    let evidence = read_member(object, "opts", &visitor.object_bindings).unwrap_or_default();
    push_site(
        visitor,
        object.span().start,
        Some(binding),
        None,
        member_string(object, "name"),
        evidence,
    );
}

// Preserve only module evidence for dynamic receivers. The graph decides
// whether that namespace actually exposes a queue.
impl QueueVisitor<'_> {
    fn uncertain_namespace(&self, receiver: &Expression<'_>, at: u32) -> Option<String> {
        let mut root = receiver
            .as_member_expression()?
            .object()
            .get_inner_expression();
        let alias = loop {
            match root {
                Expression::Identifier(id) => {
                    if let Some(init) = self
                        .object_bindings
                        .lookup(id.name.as_str(), at)
                        .and_then(|b| b.init)
                    {
                        match init.get_inner_expression() {
                            Expression::AwaitExpression(wait) => {
                                let Expression::ImportExpression(import) =
                                    wait.argument.get_inner_expression()
                                else {
                                    return None;
                                };
                                return crate::extract_helpers::static_string(&import.source);
                            }
                            Expression::Identifier(target)
                                if self
                                    .object_bindings
                                    .lookup(target.name.as_str(), target.span.start)
                                    .is_none() =>
                            {
                                return self.namespace_imports.get(target.name.as_str()).cloned()
                            }
                            _ => return None,
                        }
                    }
                    if self.object_bindings.lookup(id.name.as_str(), at).is_none() {
                        if let Some(source) = self.namespace_imports.get(id.name.as_str()) {
                            return Some(source.clone());
                        }
                    }
                    break id.name.to_string();
                }
                Expression::StaticMemberExpression(m)
                    if matches!(m.object, Expression::ThisExpression(_)) =>
                {
                    break format!("this.{}", m.property.name)
                }
                _ => root = root.as_member_expression()?.object().get_inner_expression(),
            }
        };
        self.facts
            .forwarding
            .namespace_aliases
            .iter()
            .rev()
            .find(|(span, name, _)| span.start <= at && at < span.end && name == &alias)
            .map(|(_, _, source)| source.clone())
    }
}
