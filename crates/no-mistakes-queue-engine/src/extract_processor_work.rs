//! Collect work while lexical bindings and the enclosing function are known.
//! A declaration can prepare the payload without processing it. Its later
//! references belong to that binding, even if another block reuses the name.
use crate::extract_job_id::referenced_symbol;
use crate::extract_visitor::QueueVisitor;
use no_mistakes_ts_facts::ast::property_key_name;
use no_mistakes_ts_facts::fx::FxHashSet;
use oxc_ast::ast::{
    BindingPattern, CallExpression, Expression, FormalParameters, IdentifierReference,
    VariableDeclarator,
};
use oxc_span::GetSpan;
use oxc_syntax::symbol::SymbolId;
use std::collections::BTreeMap;

#[derive(Default)]
pub(crate) struct Work {
    bindings: FxHashSet<SymbolId>,
    reads: BTreeMap<u32, u32>,
    calls: BTreeMap<u32, u32>,
    pub(crate) default_pattern: Option<u32>,
}

fn bind_payload(work: &mut Work, pattern: &BindingPattern<'_>) {
    match pattern {
        BindingPattern::BindingIdentifier(id) => work.bindings.extend(id.symbol_id.get()),
        BindingPattern::ObjectPattern(object) => {
            for prop in &object.properties {
                bind_payload(work, &prop.value);
            }
        }
        BindingPattern::AssignmentPattern(assign) => bind_payload(work, &assign.left),
        _ => {}
    }
}

fn bind_data_field(work: &mut Work, pattern: &BindingPattern<'_>) -> bool {
    let BindingPattern::ObjectPattern(object) = pattern else {
        return false;
    };
    if object.rest.is_some()
        || object.properties.iter().any(|prop| {
            prop.key.is_computed() || property_key_name(&prop.key).as_deref() != Some("data")
        })
    {
        return false;
    }
    for prop in &object.properties {
        bind_payload(work, &prop.value);
    }
    !object.properties.is_empty()
}

pub(crate) fn parameters(visitor: &mut QueueVisitor<'_>, params: &FormalParameters<'_>) {
    if let Some(BindingPattern::ObjectPattern(object)) =
        params.items.first().map(|arg| &arg.pattern)
    {
        for prop in &object.properties {
            if !prop.key.is_computed() && property_key_name(&prop.key).as_deref() == Some("data") {
                bind_payload(&mut visitor.workers.work, &prop.value);
            }
        }
    }
}

pub(crate) fn declaration(visitor: &mut QueueVisitor<'_>, decl: &VariableDeclarator<'_>) {
    if visitor.job_frames.is_empty() || !visitor.binding_is_const {
        return;
    }
    let Some(init) = decl.init.as_ref().map(Expression::get_inner_expression) else {
        return;
    };
    if visitor.tracks_job_object(init) && bind_data_field(&mut visitor.workers.work, &decl.id) {
        // This destructuring does not pass the whole job to a dispatcher.
        visitor.workers.observations.insert(init.span().start);
        return;
    }
    let payload = match init {
        Expression::StaticMemberExpression(member) => {
            member.property.name == "data" && visitor.tracks_job_object(&member.object)
        }
        Expression::Identifier(id) => bound(visitor, id),
        _ => false,
    };
    if payload {
        bind_payload(&mut visitor.workers.work, &decl.id);
    }
}

fn bound(visitor: &QueueVisitor<'_>, id: &IdentifierReference<'_>) -> bool {
    let bindings = &visitor.workers.work.bindings;
    !bindings.is_empty()
        && referenced_symbol(visitor, id).is_some_and(|symbol| bindings.contains(&symbol))
}

pub(crate) fn identifier(visitor: &mut QueueVisitor<'_>, id: &IdentifierReference<'_>) {
    if bound(visitor, id) {
        read(visitor, id.span.start);
    }
}

pub(crate) fn read(visitor: &mut QueueVisitor<'_>, start: u32) {
    if let Some(&owner) = visitor.function_stack.last() {
        visitor.workers.work.reads.insert(start, owner);
    }
}

pub(crate) fn logging(call: &CallExpression<'_>) -> bool {
    match call.callee.get_inner_expression() {
        Expression::Identifier(id) => id.name == "log",
        Expression::StaticMemberExpression(member) => {
            (member.object.is_specific_id("console") || member.object.is_specific_id("logger"))
                && matches!(
                    member.property.name.as_str(),
                    "log" | "warn" | "error" | "info" | "debug" | "trace"
                )
        }
        _ => false,
    }
}

pub(crate) fn call(visitor: &mut QueueVisitor<'_>, call: &CallExpression<'_>) {
    if !visitor.job_frames.is_empty() && !logging(call) {
        if let Some(&owner) = visitor.function_stack.last() {
            visitor.workers.work.calls.insert(call.span.start, owner);
        }
    }
}

fn contains(visitor: &QueueVisitor<'_>, node: &impl GetSpan, sites: &BTreeMap<u32, u32>) -> bool {
    let span = node.span();
    sites
        .range(span.start..span.end)
        .any(|(_, owner)| Some(owner) == visitor.function_stack.last())
}

pub(crate) fn calls(visitor: &QueueVisitor<'_>, node: &impl GetSpan) -> bool {
    contains(visitor, node, &visitor.workers.work.calls)
}

pub(crate) fn uses_payload(visitor: &QueueVisitor<'_>, node: &impl GetSpan) -> bool {
    contains(visitor, node, &visitor.workers.work.reads)
}
