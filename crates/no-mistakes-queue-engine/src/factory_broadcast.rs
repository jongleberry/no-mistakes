//! Broadcast constructor metadata propagated through configured worker factories.
use crate::extract::FileFacts;
use crate::PathRemapper;
use no_mistakes_ts_analysis::ts_resolver::ImportResolverFacade;
use std::collections::HashMap;
use std::path::PathBuf;

#[path = "factory_broadcast_owner.rs"]
mod owner;

#[derive(Clone, PartialEq, Eq)]
pub(super) enum Shape {
    Forwarded(usize),
    Defaulted,
    Fixed(Vec<String>),
    Unreadable,
    Uncertain,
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
            if let Some(shape) =
                owner::factory_shape(facts, file, path, factory, resolver, remapper)
            {
                let shape = if shape == Shape::Defaulted {
                    if file.publishers.omitted_options.contains(&index) {
                        Shape::Unreadable
                    } else {
                        Shape::Forwarded(2)
                    }
                } else {
                    shape
                };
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
        apply_shape(worker, shape);
    }
}

fn apply_shape(worker: &mut crate::extract_model::WorkerSite, shape: Shape) {
    match shape {
        Shape::Forwarded(2) => {
            worker.broadcast = true;
            // Extraction already read the third call argument into the subject fields.
        }
        Shape::Forwarded(_) => {
            worker.broadcast = true;
            unreadable(worker);
        }
        Shape::Fixed(subjects) => {
            worker.broadcast = true;
            worker.subjects = subjects;
            worker.subject_imports.clear();
            worker.subjects_unreadable = false;
        }
        Shape::Defaulted | Shape::Unreadable => {
            worker.broadcast = true;
            unreadable(worker);
        }
        Shape::Uncertain => {
            worker.broadcast_uncertain = true;
            unreadable(worker);
        }
    }
}

fn unreadable(worker: &mut crate::extract_model::WorkerSite) {
    worker.subjects.clear();
    worker.subject_imports.clear();
    worker.subjects_unreadable = true;
}

fn implementation_shape(
    facts: &HashMap<PathBuf, FileFacts>,
    owner: &std::path::Path,
    exported: &str,
) -> Option<Shape> {
    let file = facts.get(owner)?;
    let sites: Vec<_> = file
        .forwarding
        .constructors
        .iter()
        .filter(|(_, name)| *name == exported)
        .map(|(index, _)| &file.workers[*index])
        .collect();
    let Some(first) = sites.first() else {
        // A delegated construction gives no proof of an ordinary worker.
        return Some(Shape::Uncertain);
    };
    if sites.iter().all(|worker| !worker.broadcast) {
        return None;
    }
    if sites.iter().any(|worker| !worker.broadcast) {
        return Some(Shape::Uncertain);
    }
    if file.publishers.default_options.iter().any(|index| {
        file.forwarding
            .constructors
            .get(index)
            .is_some_and(|name| name == exported)
    }) {
        return Some(Shape::Defaulted);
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
