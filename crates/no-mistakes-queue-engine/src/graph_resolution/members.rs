//! Project only a proven field into the file using it. Imports follow the
//! same value exports (including barrels) as ordinary queue declarations.
use super::queue_origin::imported_origin;
use crate::extract_model::{FileFacts, LocalQueue, ProducerBinding, QueueLibrary};
use crate::facts::class_fields::Owner;
use no_mistakes_ts_analysis::ts_resolver::ImportResolverFacade;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

struct Field {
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
    key: &str,
) -> Option<Field> {
    let mut file = &facts[path];
    let mut owner = owner;
    let mut current = path.to_owned();
    // A value can be an exported instance of an imported class.
    for _ in 0..2 {
        let Owner::Import(local, construct) = owner else {
            break;
        };
        let origin = imported_origin(facts, resolver, remapper, &current, local)?;
        current = origin.file;
        file = &facts[&current];
        let members = &file.class_fields.members;
        if let Some(index) = members.classes.get(&origin.binding) {
            return field(file, *index, !construct, key);
        }
        if *construct {
            return None;
        }
        owner = members.values.get(&origin.binding)?;
    }
    let Owner::Local(index, is_static) = owner else {
        return None;
    };
    field(file, *index, *is_static, key)
}

fn field(file: &FileFacts, index: usize, is_static: bool, key: &str) -> Option<Field> {
    let members = &file.class_fields.members;
    let name = if is_static {
        format!("static {key}")
    } else {
        key.to_owned()
    };
    let id = members.fields.get(&(index, name))?;
    let library = file.queue_declaration_libraries.get(id).copied();
    let flow = members.flows.contains(id);
    let name = match file.queue_declarations.get(id) {
        Some(LocalQueue::Known(name)) => Some(name.clone()),
        _ if library.is_some() || flow || file.class_fields.unresolved.contains(id) => None,
        _ => return None,
    };
    Some(Field {
        name,
        library,
        flow,
        broadcast: file.broadcast_declarations.contains(id),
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
            let value = lookup(facts, resolver, remapper, path, owner, key);
            updates.push((path.clone(), id, value));
        }
    }
    for (path, id, value) in updates {
        let file = facts.get_mut(&path).unwrap();
        let flow = value.is_some();
        let Some(field) = value.filter(|v| !v.flow) else {
            file.producers
                .retain(|p| !matches!(p.binding,ProducerBinding::Local(at) if at==id));
            if flow {
                if let Some(sites) = file.class_fields.members.flow_calls.remove(&id) {
                    file.producers.extend(sites);
                }
            }
            continue;
        };
        if let Some(name) = field.name {
            file.queue_declarations.insert(id, LocalQueue::Known(name));
        } else {
            file.class_fields.unresolved.insert(id);
        }
        if field.broadcast {
            file.broadcast_declarations.insert(id);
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
