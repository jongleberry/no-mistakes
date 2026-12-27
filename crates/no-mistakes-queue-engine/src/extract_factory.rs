use crate::extract_model::LocalQueue;
use crate::extract_visitor::QueueVisitor;
use oxc_ast::ast::{Argument, CallExpression, Expression};
pub(super) fn note_named_import(
    visitor: &mut QueueVisitor<'_>,
    imported: &str,
    local: &str,
    source: &str,
) {
    visitor.facts.string_imports.insert(
        local.to_string(),
        (source.to_string(), imported.to_string()),
    );
    if let Some(index) = queue_name_index(visitor, imported) {
        visitor.queue_name_index.insert(local.to_string(), index);
    }
    if let Some(spec) = visitor
        .roles
        .enqueue
        .iter()
        .find(|spec| spec.callee == imported)
        .and_then(|spec| spec.positional())
    {
        visitor.enqueue_factories.insert(local.to_string(), spec);
    }
    if let Some(spec) = visitor
        .roles
        .worker
        .iter()
        .find(|spec| spec.callee == imported)
    {
        visitor
            .worker_factories
            .insert(local.to_string(), (spec.name, spec.processor));
    }
}
pub(super) fn note_queue_binding<'a>(
    visitor: &mut QueueVisitor<'a>,
    name: &str,
    call: &CallExpression<'a>,
    declaration: u32,
) -> bool {
    let Expression::Identifier(id) = &call.callee else {
        return false;
    };
    let Some(&index) = visitor.queue_name_index.get(id.name.as_str()) else {
        return false;
    };
    let Some(arg) = call.arguments.get(index) else {
        return false;
    };
    let (queue_name, queue_import) = visitor.declared_queue_name(arg, declaration);
    if let Some(queue_name) = queue_name.clone() {
        visitor.note_queue_declaration(name, declaration, LocalQueue::Known(queue_name));
    } else if let Some(imported) = queue_import {
        visitor.note_queue_declaration(name, declaration, LocalQueue::ImportedName(imported));
    } else {
        visitor.note_module_queue(name, declaration);
        super::job_options::note_unnamed_factory(
            visitor,
            declaration,
            id.name.as_str(),
            index,
            call,
        );
        return false;
    }
    super::job_options::note_factory_defaults(
        visitor,
        declaration,
        id.name.as_str(),
        queue_name.as_deref(),
        index,
        call,
    );
    true
}
fn queue_name_index(visitor: &QueueVisitor<'_>, imported: &str) -> Option<usize> {
    if let Some(spec) = visitor
        .roles
        .queue
        .iter()
        .find(|spec| spec.callee == imported)
    {
        return Some(spec.name);
    }
    visitor
        .configured_factory_names
        .iter()
        .any(|name| name == imported)
        .then_some(0)
}
pub(crate) fn identifier_arg(arg: &Argument<'_>) -> Option<String> {
    match arg.as_expression() {
        Some(Expression::Identifier(id)) => Some(id.name.as_str().to_string()),
        _ => None,
    }
}

#[path = "extract_factory_calls.rs"]
mod calls;
#[path = "extract_factory_dedup.rs"]
mod dedup;
#[path = "extract_factory_default.rs"]
mod default_export;
pub(super) use default_export::{note_export_default, resolve_default_function};
#[path = "extract_factory_exports.rs"]
mod exports;
#[path = "extract_factory_index.rs"]
#[doc(hidden)]
pub mod index;
#[path = "extract_factory_walk.rs"]
mod job_scope;
#[path = "extract_factory_scope.rs"]
mod scope;

pub(super) use calls::{note_factory_call, note_wait, scheduler_factories};
pub(super) use dedup::{dedup_id_token, note_self_dedup, visit_variable_declaration};
pub(super) use exports::{
    note_export, note_export_all, note_export_from, note_exported_declaration,
    publish_reexported_queues,
};
pub(super) use index::queue_index;
pub(super) use job_scope::{visit_arrow, visit_function, visit_switch};
pub(super) use scope::{visit_block, visit_body, visit_catch, visit_class};
pub(super) use scope::{visit_for, visit_for_in, visit_for_of, visit_static_block};
