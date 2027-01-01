//! Project only a proven field into the file using it. Imports follow the
//! same value exports (including barrels) as ordinary queue declarations.
use super::{member_flow::activate_flow, queue_origin::imported_origin};
use crate::extract_model::{FileFacts, LocalQueue, QueueLibrary};
use crate::facts::class_fields::Owner;
use no_mistakes_ts_analysis::ts_resolver::ImportResolverFacade;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

enum Read {
    Field(Field),
    Namespace(String),
    Uncertain,
    Other,
}

struct Field {
    origin: (PathBuf, u32),
    name: Option<String>,
    library: Option<QueueLibrary>,
    broadcast: bool,
    flow: bool,
}

fn lookup<R: ImportResolverFacade>(
    facts: &HashMap<PathBuf, FileFacts>,
    resolver: &R,
    remapper: &dyn crate::PathRemapper,
    path: &Path,
    owner: &Owner,
    key: Option<&str>,
) -> Read {
    let mut file = &facts[path];
    let mut owner = owner;
    let mut current = path.to_owned();
    // An exported instance may itself construct an imported class.
    for _ in 0..2 {
        let Owner::Import(local, construct) = owner else {
            break;
        };
        let Some(origin) = imported_origin(facts, resolver, remapper, &current, local) else {
            // An unread project module or broken barrel is not evidence of
            // an unrelated receiver. Do not infer queues in external packages.
            if key.is_none() {
                if let Some((source, name)) = crate::export_origin::imported_binding(file, local) {
                    if resolver
                        .resolve(source, &current)
                        .and_then(|p| remapper.remap(&p))
                        .and_then(|p| facts.get(&p))
                        .is_some_and(|f| f.forwarding.namespace_exports.contains_key(name))
                    {
                        return Read::Other;
                    }
                }
            }
            let project =
                crate::export_origin::imported_binding(file, local).is_some_and(|(source, _)| {
                    source.starts_with("./")
                        || source.starts_with("../")
                        || resolver.matches_paths_alias(source, &current)
                        || resolver
                            .resolve(source, &current)
                            .and_then(|p| remapper.remap(&p))
                            .is_some()
                });
            return if project {
                Read::Uncertain
            } else {
                Read::Other
            };
        };
        current = origin.file;
        file = &facts[&current];
        let members = &file.class_fields.members;
        if let Some(index) = members.classes.get(&origin.binding) {
            return field(file, current, *index, !construct, key);
        }
        if *construct {
            return Read::Other;
        }
        let Some(next) = members.values.get(&origin.binding) else {
            return Read::Other;
        };
        owner = next;
    }
    let Owner::Local(index, is_static) = owner else {
        return Read::Uncertain;
    };
    field(file, current, *index, *is_static, key)
}

fn field(
    file: &FileFacts,
    path: PathBuf,
    index: usize,
    is_static: bool,
    key: Option<&str>,
) -> Read {
    let members = &file.class_fields.members;
    let Some(key) = key else {
        return Read::Uncertain;
    };
    let name = if is_static {
        format!("static {key}")
    } else {
        key.to_owned()
    };
    let Some(id) = members.fields.get(&(index, name)) else {
        return Read::Other;
    };
    let library = file.queue_declaration_libraries.get(id).copied();
    let flow = members.flows.contains(id);
    let name = match file.queue_declarations.get(id) {
        Some(LocalQueue::Known(name)) => Some(name.clone()),
        _ if library.is_some() || flow || file.class_fields.unresolved.contains(id) => None,
        _ => return Read::Other,
    };
    Read::Field(Field {
        origin: (path, *id),
        name,
        library,
        flow,
        broadcast: file.broadcast_declarations.contains(id) || file.broadcast_types.contains(id),
    })
}

pub(crate) fn resolve<R: ImportResolverFacade>(
    facts: &mut HashMap<PathBuf, FileFacts>,
    resolver: &R,
    remapper: &dyn crate::PathRemapper,
) {
    let mut updates = Vec::new();
    for (path, file) in facts.iter() {
        for (&id, (owner, key)) in &file.class_fields.members.reads {
            let mut value = lookup(facts, resolver, remapper, path, owner, key.as_deref());
            if !matches!(value, Read::Field(_)) {
                if let Some(reference) = file.class_fields.members.namespace.get(&id) {
                    if imported_origin(facts, resolver, remapper, path, reference).is_some() {
                        value = Read::Namespace(reference.clone());
                    }
                }
            }
            updates.push((path.clone(), id, value));
        }
    }
    for (path, id, value) in updates {
        let file = facts.get_mut(&path).unwrap();
        let field = match value {
            Read::Namespace(reference) => {
                file.queue_declarations
                    .insert(id, LocalQueue::ImportedQueue(reference));
                continue;
            }
            Read::Other => {
                file.class_fields.imported.insert(id);
                continue;
            }
            Read::Uncertain => {
                file.class_fields.unresolved.insert(id);
                file.broadcast_types.insert(id);
                continue;
            }
            Read::Field(field) => field,
        };
        if field.flow {
            activate_flow(file, id);
            file.class_fields.imported.insert(id);
            continue;
        }
        file.class_fields.members.origins.insert(id, field.origin);
        if let Some(name) = field.name {
            file.queue_declarations.insert(id, LocalQueue::Known(name));
        } else {
            file.class_fields.unresolved.insert(id);
        }
        if field.broadcast {
            file.broadcast_declarations.insert(id);
            file.broadcast_types.insert(id);
        }
        if let Some(library) = field.library {
            file.queue_declaration_libraries.insert(id, library);
        }
    }
    for file in facts
        .values_mut()
        .filter(|file| !file.class_fields.members.workers.is_empty())
    {
        let data = &mut **file;
        for &(index, id) in &data.class_fields.members.workers {
            if let Some(LocalQueue::Known(name)) = data.queue_declarations.get(&id) {
                data.workers[index].queue_name = Some(name.clone());
            }
        }
    }
}
