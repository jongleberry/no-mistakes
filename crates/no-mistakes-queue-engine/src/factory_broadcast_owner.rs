//! Worker-factory export-chain resolution for broadcast constructor metadata.
use super::{implementation_shape, Shape};
use crate::export_origin::{follow_export_candidates, ExportEnd, FollowKind};
use crate::extract::FileFacts;
use crate::extract_model::WorkerFactory;
use crate::PathRemapper;
use no_mistakes_ts_analysis::ts_resolver::ImportResolverFacade;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

pub(super) fn factory_shape<R: ImportResolverFacade>(
    facts: &HashMap<PathBuf, FileFacts>,
    file: &FileFacts,
    path: &Path,
    factory: &WorkerFactory,
    resolver: &R,
    remapper: &dyn PathRemapper,
) -> Option<Shape> {
    let Some((start, export)) = export_start(file, path, factory, resolver, remapper) else {
        return Some(Shape::Uncertain);
    };
    let followed = follow_export_candidates(
        facts,
        resolver,
        remapper,
        &start,
        &export,
        FollowKind::Value,
    );
    if let Some(ExportEnd::Origin(origin)) = followed
        .followed
        .end
        .as_ref()
        .filter(|_| !followed.unresolved)
    {
        let binding = if origin.binding == "default" {
            facts[&origin.file]
                .default_function_name
                .as_deref()
                .unwrap_or("default")
        } else {
            &origin.binding
        };
        return implementation_shape(facts, &origin.file, binding);
    }
    let mut unreadable = followed.unresolved
        || followed.candidates.is_empty()
        || !followed.unread.is_empty()
        || matches!(followed.followed.end, Some(ExportEnd::NoFacts { .. }));
    for origin in &followed.candidates {
        if implementation_shape(facts, &origin.file, &origin.binding).is_some() {
            unreadable = true;
        }
    }
    unreadable.then_some(Shape::Uncertain)
}

fn export_start<R: ImportResolverFacade>(
    file: &FileFacts,
    path: &Path,
    factory: &WorkerFactory,
    resolver: &R,
    remapper: &dyn PathRemapper,
) -> Option<(PathBuf, String)> {
    let (source, exported) = if let Some(namespace) = &factory.namespace {
        (
            file.namespace_imports.get(namespace)?.clone(),
            factory.callee.clone(),
        )
    } else {
        let import = file
            .imports
            .iter()
            .find(|import| import.local == factory.callee)?;
        (import.source.clone(), import.imported.clone())
    };
    let owner = resolver
        .resolve(&source, path)
        .and_then(|path| remapper.remap(&path))?;
    Some((owner, exported))
}

#[cfg(test)]
#[path = "factory_broadcast_owner_tests.rs"]
mod tests;
