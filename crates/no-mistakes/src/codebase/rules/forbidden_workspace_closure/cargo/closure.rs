use super::{
    edges::Edge,
    manifest::{Member, Workspace},
    Dependency, Names, Nodes, PackageNode,
};
use std::collections::{BTreeMap, VecDeque};

// Unify feature requests per origin. Revisit a member only when an additional
// feature reaches it, including through a later arm of a diamond.
pub(super) fn project(ws: &Workspace, start: &str, features: &Names) -> (Nodes, Names) {
    let mut initial = features.clone();
    initial.insert("default".into());
    let mut pending = VecDeque::from([(start.to_string(), false, initial)]);
    let mut requested: BTreeMap<String, Names> = BTreeMap::new();
    let mut nodes = Nodes::new();
    let mut errors = Names::new();
    while let Some((name, host, next)) = pending.pop_front() {
        let id = unit(&name, host);
        let current = requested.entry(id.clone()).or_default();
        if nodes.contains_key(&id) && next.is_subset(current) {
            continue;
        }
        current.extend(next);
        let member = &ws.members[&name];
        let host = host || (ws.separate_build && member.proc_macro);
        let active = expand(member, current);
        let mut deps = Vec::new();
        for edge in member.edges.iter().filter(|e| enabled(e, &active)) {
            if ws.local(edge) {
                let child = &ws.members[&edge.name];
                let build =
                    host || (ws.separate_build && (edge.kind == "build" || child.proc_macro));
                pending.push_back((edge.name.clone(), build, forwarded(edge, &active)));
                let version = &child.version;
                deps.push(Dependency {
                    name: edge.name.clone(),
                    resolved_name: Some(format!("{}@{version}", edge.name)),
                    workspace_name: Some(unit(&edge.name, build)),
                    field: edge.kind.into(),
                });
            } else if edge.path.is_some() {
                errors.insert(format!(
                    "unresolved path dependency {name} -> {}",
                    edge.name
                ));
            } else {
                match ws.lock.external(&name, member, edge, &mut nodes) {
                    Ok(dep) => deps.push(dep),
                    Err(error) => {
                        errors.insert(error.to_string());
                    }
                }
            }
        }
        deps.sort_by(|a, b| a.workspace_name.cmp(&b.workspace_name));
        nodes.insert(
            id,
            PackageNode {
                manifest: member.path.clone(),
                deps,
            },
        );
    }
    (nodes, errors)
}

fn unit(name: &str, host: bool) -> String {
    if host {
        format!("{name} (build)")
    } else {
        name.to_owned()
    }
}

fn expand(member: &Member, requests: &Names) -> Names {
    let mut active = Names::new();
    let mut pending: Vec<_> = requests.iter().cloned().collect();
    while let Some(feature) = pending.pop() {
        if !active.insert(feature.clone()) {
            continue;
        }
        if let Some(values) = member.features.get(&feature) {
            pending.extend(values.iter().cloned());
        } else if member
            .edges
            .iter()
            .any(|edge| edge.optional && edge.alias == feature)
        {
            pending.push(format!("dep:{feature}"));
        }
        if let Some((alias, _)) = feature.split_once('/') {
            if !alias.ends_with('?') {
                pending.push(format!("dep:{alias}"));
                if member.features.contains_key(alias) {
                    pending.push(alias.to_owned());
                }
            }
        }
    }
    active
}

fn enabled(edge: &Edge, active: &Names) -> bool {
    edge.kind != "dev" && (!edge.optional || active.contains(&format!("dep:{}", edge.alias)))
}

fn forwarded(edge: &Edge, active: &Names) -> Names {
    let mut requested = edge.features.clone();
    for item in active {
        if let Some((alias, feature)) = item.split_once('/') {
            if alias.trim_end_matches('?') == edge.alias {
                requested.insert(feature.into());
            }
        }
    }
    requested
}
