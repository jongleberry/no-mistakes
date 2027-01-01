use super::{capture, context::Context, demand, QueueVisitor};
use crate::extract_model::{wrapper::WrapperSite, FileFacts, LocalQueue, ProducerBinding};
use crate::factory_resolve::follow::{lookup, Want};
use crate::{follow_export, ExportEnd, FollowKind, PathRemapper};
use no_mistakes_ts_analysis::ts_resolver::ImportResolverFacade;
use oxc_ast::ast::{
    BindingPattern, CallExpression, Declaration, Expression, Program, Statement,
    VariableDeclarationKind,
};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

#[derive(Default, Clone, Debug)]
pub(crate) struct Senders {
    pub(crate) calls: Box<[Call]>,
}

#[derive(Clone, Debug)]
pub(crate) struct Call {
    import: Option<usize>,
    line: usize,
    pub(crate) context: Option<Box<Context>>,
}

pub(crate) fn note<'a>(v: &mut QueueVisitor<'a>, call: &CallExpression<'a>) -> bool {
    let Expression::Identifier(id) = call.callee.get_inner_expression() else {
        return false;
    };
    let local = id.name.as_str();
    if !demand::imported(v, &call.callee) {
        return false;
    }
    let context = Context::read(v, call);
    if context.is_some() {
        v.workers.own_imported_sender(v.sender_imports.calls.len());
    }
    let line = crate::source::line_number(v.source, call.span.start);
    v.sender_imports.calls.push((local, line, context));
    true
}

pub(crate) fn finish<'a>(v: &mut QueueVisitor<'a>, program: &'a Program<'a>) {
    // Resolve after the walk so imports following a call also have a slot.
    // Keep a slot for every recorded worker index, including non-value imports.
    let slots = &v.sender_imports.slots;
    v.facts.returned.senders.calls = v
        .sender_imports
        .calls
        .drain(..)
        .map(|(local, line, context)| {
            let import = slots.get(local).copied();
            Call {
                import,
                line,
                context,
            }
        })
        .collect();
    if !v.facts.returned.enabled || !v.source.contains("export") {
        return;
    }
    for stmt in &program.body {
        let vars = match stmt {
            Statement::ExportDeclaration(export) => {
                let Declaration::VariableDeclaration(vars) = &export.declaration else {
                    continue;
                };
                vars
            }
            Statement::VariableDeclaration(vars) => vars,
            _ => continue,
        };
        if vars.kind != VariableDeclarationKind::Const {
            continue;
        }
        for var in &vars.declarations {
            let (BindingPattern::BindingIdentifier(id), Some(Expression::CallExpression(factory))) = (
                &var.id,
                var.init.as_ref().map(Expression::get_inner_expression),
            ) else {
                continue;
            };
            let name = id.name.as_str();
            if !(v.facts.exported_values.contains(name)
                || v.facts.reexports.iter().any(|(_, local)| local == name))
            {
                continue;
            }
            capture(v, factory, None, Some(name));
        }
    }
}

type Files = HashMap<PathBuf, FileFacts>;
pub(crate) type Templates =
    HashMap<(PathBuf, String), (WrapperSite, ProducerBinding, Option<String>)>;

pub(crate) fn publish<R: ImportResolverFacade>(
    files: &mut Files,
    resolver: &R,
    remapper: &dyn PathRemapper,
    templates: Templates,
) {
    if templates.is_empty() {
        return;
    }
    let mut names: HashSet<_> = templates.keys().map(|(_, name)| name.as_str()).collect();
    // Skip unrelated imports before asking the canonical resolver to follow a barrel.
    for f in files.values() {
        names.extend(f.reexports.iter().map(|(alias, _)| alias.as_str()));
        names.extend(f.export_from.keys().map(String::as_str));
    }
    let mut pending = Vec::new();
    for (path, file) in files.iter() {
        for call in &file.returned.senders.calls {
            let Some(import) = call
                .import
                .and_then(|index| file.imports.get(index))
                .filter(|i| names.contains(i.imported.as_str()))
            else {
                continue;
            };
            let Some(module) = resolver
                .resolve(&import.source, path)
                .and_then(|p| remapper.remap(&p))
            else {
                continue;
            };
            let Some(ExportEnd::Origin(origin)) = follow_export(
                files,
                resolver,
                remapper,
                &module,
                &import.imported,
                FollowKind::Value,
            )
            .end
            else {
                continue;
            };
            let Some((template, binding, job)) =
                templates.get(&(origin.file.clone(), origin.binding))
            else {
                continue;
            };
            let mut wrapper = template.clone();
            wrapper.options.line = call.line;
            wrapper.worker_index = call.context.as_ref().and_then(|c| c.worker_index);
            super::context::apply(&mut wrapper, call.context.as_deref());
            wrapper.library = wrapper.library.or_else(|| {
                crate::graph_resolution::binding_queue_library(
                    files,
                    resolver,
                    remapper,
                    &origin.file,
                    files.get(&origin.file)?,
                    binding,
                )
            });
            let queue = queue_name(files, resolver, remapper, &origin.file, binding)
                .map_or(ProducerBinding::Unknown, ProducerBinding::QueueName);
            pending.push((path.clone(), wrapper, queue, job.clone()));
        }
    }
    for (path, wrapper, queue, job) in pending {
        let file = files.get_mut(&path).expect("captured caller");
        super::super::resolve::publish(file, &path, wrapper, queue, job, true);
    }
}

pub(super) fn queue_name<R: ImportResolverFacade>(
    files: &Files,
    resolver: &R,
    remapper: &dyn PathRemapper,
    path: &Path,
    binding: &ProducerBinding,
) -> Option<String> {
    let local = match binding {
        ProducerBinding::Named(local) => local,
        ProducerBinding::QueueName(name) => return Some(name.clone()),
        ProducerBinding::Local(at) => match files.get(path)?.queue_declarations.get(at)? {
            LocalQueue::Known(name) => return Some(name.clone()),
            LocalQueue::ImportedQueue(local) => local,
            LocalQueue::ImportedName(_) => return None,
        },
        _ => return None,
    };
    lookup(files, resolver, remapper, path, local, Want::Queue)
}
