use super::FileFacts;
use crate::facts::class_fields::BOUND_DEFAULT;
use crate::{follow_export, ExportEnd, ExportOrigin, FollowKind};
use no_mistakes_ts_analysis::ts_resolver::ImportResolverFacade;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

#[derive(Clone, Copy)]
pub(crate) enum Want<'a> {
    Property(&'a str),
    StableString,
    StableName,
    JobName,
    Queue,
    Either,
    Definition,
}

pub(crate) fn lookup<R: ImportResolverFacade>(
    facts: &HashMap<PathBuf, FileFacts>,
    resolver: &R,
    remapper: &dyn crate::PathRemapper,
    path: &Path,
    local: &str,
    want: Want<'_>,
) -> Option<String> {
    let file = facts.get(path)?;
    let (specifier, imported) = file
        .string_imports
        .get(local)
        .or_else(|| file.export_from.get(local))?
        .clone();
    lookup_export(facts, resolver, remapper, path, &specifier, &imported, want)
}

pub(super) fn reexport_queue<R: ImportResolverFacade>(
    facts: &HashMap<PathBuf, FileFacts>,
    resolver: &R,
    remapper: &dyn crate::PathRemapper,
    path: &Path,
    file: &FileFacts,
    exported: &str,
    local: &str,
) -> Option<String> {
    if let Some((specifier, imported)) = file.export_from.get(exported).cloned() {
        return lookup_export(
            facts,
            resolver,
            remapper,
            path,
            &specifier,
            &imported,
            Want::Queue,
        );
    }
    let target = file
        .imported_queue_aliases
        .get(local)
        .map_or(local, String::as_str);
    file.queue_bindings
        .get(local)
        .cloned()
        .or_else(|| lookup(facts, resolver, remapper, path, target, Want::Queue))
}

pub(crate) fn lookup_export<R: ImportResolverFacade>(
    facts: &HashMap<PathBuf, FileFacts>,
    resolver: &R,
    remapper: &dyn crate::PathRemapper,
    path: &Path,
    specifier: &str,
    imported: &str,
    want: Want<'_>,
) -> Option<String> {
    let (origin, requested, via_bound_default) =
        origin_of(facts, resolver, remapper, path, specifier, imported, want)?;
    read_origin(facts, &origin, &requested, want, via_bound_default)
}

pub(crate) struct QueueOrigin {
    pub path: PathBuf,
    pub binding: String,
    pub queue_name: String,
}

pub(crate) fn lookup_queue_origin<R: ImportResolverFacade>(
    facts: &HashMap<PathBuf, FileFacts>,
    resolver: &R,
    remapper: &dyn crate::PathRemapper,
    path: &Path,
    local: &str,
) -> Option<QueueOrigin> {
    let file = facts.get(path)?;
    let (specifier, imported) = file
        .string_imports
        .get(local)
        .or_else(|| file.export_from.get(local))?
        .clone();
    let (origin, _, _) = origin_of(
        facts,
        resolver,
        remapper,
        path,
        &specifier,
        &imported,
        Want::Definition,
    )?;
    let queue_name = facts
        .get(&origin.file)?
        .queue_bindings
        .get(&origin.binding)?
        .clone();
    Some(QueueOrigin {
        path: origin.file,
        binding: origin.binding,
        queue_name,
    })
}

/// Whether an import holds a queue, with or without a file that declares it.
pub(crate) fn names_a_queue<R: ImportResolverFacade>(
    facts: &HashMap<PathBuf, FileFacts>,
    resolver: &R,
    remapper: &dyn crate::PathRemapper,
    path: &Path,
    binding: &str,
) -> bool {
    lookup(facts, resolver, remapper, path, binding, Want::Queue).is_some()
}

fn origin_of<R: ImportResolverFacade>(
    facts: &HashMap<PathBuf, FileFacts>,
    resolver: &R,
    remapper: &dyn crate::PathRemapper,
    path: &Path,
    specifier: &str,
    imported: &str,
    want: Want<'_>,
) -> Option<(ExportOrigin, String, bool)> {
    let target = resolver
        .resolve(specifier, path)
        .and_then(|next| remapper.remap(&next))?;
    let kind = if matches!(want, Want::JobName) {
        FollowKind::JobName
    } else if export::stable_query(want) {
        FollowKind::Stable
    } else {
        FollowKind::Value
    };
    let followed = follow_export(facts, resolver, remapper, &target, imported, kind);
    match followed.end? {
        ExportEnd::Origin(origin) => {
            let requested = followed
                .origin_requested
                .unwrap_or_else(|| origin.export.clone());
            Some((origin, requested, followed.via_bound_default))
        }
        ExportEnd::NoFacts { .. } => None,
    }
}

fn read_origin(
    facts: &HashMap<PathBuf, FileFacts>,
    origin: &ExportOrigin,
    requested: &str,
    want: Want<'_>,
    allow_bound_default: bool,
) -> Option<String> {
    let file = facts.get(&origin.file)?;
    export::direct_export(file, requested, want)
        .or_else(|| {
            (requested != origin.export)
                .then(|| export::direct_export(file, &origin.export, want))
                .flatten()
        })
        .or_else(|| binding_queue_name(file, &origin.binding, want))
        .or_else(|| {
            (allow_bound_default && origin.export == "default")
                .then(|| export::direct_export(file, BOUND_DEFAULT, want))
                .flatten()
        })
}

fn binding_queue_name(file: &FileFacts, binding: &str, want: Want<'_>) -> Option<String> {
    match want {
        Want::Queue | Want::Either | Want::Definition | Want::StableName => {
            file.queue_bindings.get(binding).cloned()
        }
        Want::JobName => file.named_job_strings.get(binding).cloned(),
        Want::Property(_) | Want::StableString => None,
    }
}

#[path = "factory_resolve_export.rs"]
mod export;
