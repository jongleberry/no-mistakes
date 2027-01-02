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
    let mut sites = file
        .forwarding
        .constructors
        .iter()
        .filter(|(_, name)| *name == exported)
        .map(|(index, _)| {
            let worker = &file.workers[*index];
            if worker.broadcast_uncertain {
                return Some(Shape::Uncertain);
            }
            if !worker.broadcast {
                return None;
            }
            Some(if file.publishers.default_options.contains(index) {
                Shape::Defaulted
            } else if let Some(parameter) = worker.broadcast_options_parameter {
                Shape::Forwarded(parameter)
            } else if worker.subjects_unreadable {
                Shape::Unreadable
            } else {
                Shape::Fixed(worker.subjects.clone())
            })
        });
    let Some(mut shape) = sites.next() else {
        // A delegated construction gives no proof of an ordinary worker.
        return Some(Shape::Uncertain);
    };
    for sibling in sites {
        if sibling == Some(Shape::Uncertain)
            || shape == Some(Shape::Uncertain)
            || sibling.is_some() != shape.is_some()
        {
            return Some(Shape::Uncertain);
        }
        if sibling != shape {
            shape = Some(Shape::Unreadable);
        }
    }
    shape
}

#[cfg(test)]
#[path = "factory_broadcast_tests.rs"]
mod tests;
