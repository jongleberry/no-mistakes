//! Where a receiver is declared, for receivers whose queue name is unknown.

use crate::export_origin::imported_binding;
use crate::extract_model::{FileFacts, LocalQueue, ProducerBinding};
use crate::{follow_export, ExportEnd, ExportOrigin, FollowKind};
use no_mistakes_ts_analysis::ts_resolver::ImportResolverFacade;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

pub(super) fn imported_origin<R: ImportResolverFacade>(
    facts: &HashMap<PathBuf, FileFacts>,
    resolver: &R,
    remapper: &dyn crate::PathRemapper,
    path: &Path,
    local: &str,
) -> Option<ExportOrigin> {
    let (specifier, imported) = imported_binding(facts.get(path)?, local)?;
    let source = resolver
        .resolve(specifier, path)
        .and_then(|source| remapper.remap(&source))?;
    let followed = follow_export(
        facts,
        resolver,
        remapper,
        &source,
        imported,
        FollowKind::Value,
    );
    match followed.end {
        Some(ExportEnd::Origin(origin)) => Some(origin),
        Some(ExportEnd::NoFacts { .. }) | None => None,
    }
}

/// The imported name a receiver stands for.
pub(super) fn imported_name<'a>(
    file: &'a FileFacts,
    binding: &'a ProducerBinding,
) -> Option<&'a str> {
    match binding {
        ProducerBinding::Named(name) => Some(name),
        ProducerBinding::Local(declaration) => match file.queue_declarations.get(declaration)? {
            LocalQueue::ImportedQueue(name) => Some(name),
            _ => None,
        },
        ProducerBinding::Flow(_) | ProducerBinding::QueueName(_) | ProducerBinding::Unknown => None,
    }
}

/// The file and declaration of the receiver. The caller checks that a queue is
/// constructed there.
pub(super) fn receiver_declaration<R: ImportResolverFacade>(
    facts: &HashMap<PathBuf, FileFacts>,
    resolver: &R,
    remapper: &dyn crate::PathRemapper,
    path: &Path,
    binding: &ProducerBinding,
) -> Option<(PathBuf, u32)> {
    let Some(name) = imported_name(facts.get(path)?, binding) else {
        let ProducerBinding::Local(declaration) = binding else {
            return None;
        };
        return Some(
            facts[path]
                .class_fields
                .members
                .origins
                .get(declaration)
                .cloned()
                .unwrap_or_else(|| (path.to_path_buf(), *declaration)),
        );
    };
    let origin = imported_origin(facts, resolver, remapper, path, name)?;
    let file = facts.get(&origin.file)?;
    let declaration = *file.queue_binding_declarations.get(&origin.binding)?;
    Some((origin.file, declaration))
}

/// Whether an unresolved receiver may be a queue: its file or the file that
/// declares it imports a queue package, or it is a configured queue factory's
/// result.
pub(crate) fn may_be_queue<R: ImportResolverFacade>(
    facts: &HashMap<PathBuf, FileFacts>,
    resolver: &R,
    remapper: &dyn crate::PathRemapper,
    path: &Path,
    binding: &ProducerBinding,
) -> bool {
    let Some(file) = facts.get(path) else {
        return false;
    };
    if file.has_queue_package_import {
        return true;
    }
    let declared = receiver_declaration(facts, resolver, remapper, path, binding);
    if let Some((origin, declaration)) = declared {
        let origin = &facts[&origin];
        let named = origin.queue_declarations.get(&declaration);
        if origin.unnamed_factory_queues.contains_key(&declaration)
            || origin.class_fields.unresolved.contains(&declaration)
            || matches!(
                named,
                Some(LocalQueue::Known(_) | LocalQueue::ImportedName(_))
            )
        {
            return true;
        }
    }
    imported_name(file, binding)
        .and_then(|name| imported_origin(facts, resolver, remapper, path, name))
        .and_then(|origin| facts.get(&origin.file))
        .is_some_and(|origin| origin.has_queue_package_import)
}
