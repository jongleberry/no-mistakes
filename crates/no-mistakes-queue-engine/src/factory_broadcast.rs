//! Broadcast constructor metadata propagated through configured worker factories.
use crate::extract::FileFacts;
use crate::extract_model::WorkerFactory;
use crate::PathRemapper;
use no_mistakes_ts_analysis::ts_resolver::ImportResolverFacade;
use std::collections::HashMap;
use std::path::PathBuf;

#[derive(Clone, PartialEq, Eq)]
enum Shape {
    Forwarded(usize),
    Fixed(Vec<String>),
    Unreadable,
}

pub(crate) fn resolve<R: ImportResolverFacade>(
    facts: &mut HashMap<PathBuf, FileFacts>,
    resolver: &R,
    remapper: &dyn PathRemapper,
) {
    let mut updates = Vec::new();
    for (path, file) in facts.iter() {
        for (index, worker) in file.workers.iter().enumerate() {
            let Some(factory) = &worker.worker_factory else {
                continue;
            };
            let Some((owner, exported)) = owner(file, path, factory, resolver, remapper) else {
                continue;
            };
            if let Some(shape) = shape(facts, &owner, &exported) {
                updates.push((path.clone(), index, shape));
            }
        }
    }
    for (path, index, shape) in updates {
        let Some(worker) = facts
            .get_mut(&path)
            .and_then(|file| file.workers.get_mut(index))
        else {
            continue;
        };
        worker.broadcast = true;
        match shape {
            Shape::Forwarded(2) => {
                // Extraction already read the third call argument into the subject fields.
            }
            Shape::Forwarded(_) => {
                worker.subjects.clear();
                worker.subject_imports.clear();
                worker.subjects_unreadable = true;
            }
            Shape::Fixed(subjects) => {
                worker.subjects = subjects;
                worker.subject_imports.clear();
                worker.subjects_unreadable = false;
            }
            Shape::Unreadable => {
                worker.subjects.clear();
                worker.subject_imports.clear();
                worker.subjects_unreadable = true;
            }
        }
    }
}

fn owner<R: ImportResolverFacade>(
    file: &FileFacts,
    path: &std::path::Path,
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

fn shape(
    facts: &HashMap<PathBuf, FileFacts>,
    owner: &std::path::Path,
    exported: &str,
) -> Option<Shape> {
    let file = facts.get(owner)?;
    let sites: Vec<_> = file
        .forwarding
        .workers
        .iter()
        .filter(|(_, name)| *name == exported)
        .filter_map(|(line, _)| file.workers.iter().find(|worker| worker.line == *line))
        .collect();
    let first = sites.first()?;
    if sites.iter().all(|worker| !worker.broadcast) {
        return None;
    }
    if sites.iter().any(|worker| !worker.broadcast) {
        return Some(Shape::Unreadable);
    }
    if sites.len() == 1 {
        if let Some(parameter) = first.broadcast_options_parameter {
            return Some(Shape::Forwarded(parameter));
        }
        return fixed_shape(first).or(Some(Shape::Unreadable));
    }
    let shapes: Vec<_> = sites
        .iter()
        .filter_map(|worker| fixed_shape(worker))
        .collect();
    if shapes.len() == sites.len() && shapes.iter().all(|shape| *shape == shapes[0]) {
        return shapes.into_iter().next();
    }
    Some(Shape::Unreadable)
}

fn fixed_shape(worker: &crate::extract_model::WorkerSite) -> Option<Shape> {
    if let Some(parameter) = worker.broadcast_options_parameter {
        return Some(Shape::Forwarded(parameter));
    }
    (!worker.subjects_unreadable).then(|| Shape::Fixed(worker.subjects.clone()))
}

#[cfg(test)]
#[path = "factory_broadcast_tests.rs"]
mod tests;
