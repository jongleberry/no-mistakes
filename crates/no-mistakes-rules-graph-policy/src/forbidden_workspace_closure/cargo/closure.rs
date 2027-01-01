use super::{
    edges::Edge,
    manifest::{Member, Workspace},
    scan, Dependency, Names, Nodes, PackageNode, Policy, RuleFinding,
};
use std::collections::{BTreeMap, VecDeque};

// Validate the complete configured selection before walking any root. Otherwise
// a misspelled optional feature can make a forbidden dependency disappear.
pub(super) fn validated_roots<'a>(
    ws: &'a Workspace,
    policy: &Policy,
    input: &'a scan::ScanInput<'_>,
    out: &mut Vec<RuleFinding>,
) -> Vec<(&'a str, &'a Member)> {
    let mut starts = Vec::new();
    for start in &input.opts.packages {
        let Some(member) = ws.members.get(start) else {
            out.push(scan::config_finding_about(
                input.anchor,
                input.anchor.option_line("packages"),
                format!("unknown member: {start}"),
                &format!("unknown Cargo workspace member '{start}'"),
            ));
            continue;
        };
        if !input.source_filter.is_match(&member.path) {
            continue;
        }
        for feature in &policy.features {
            if !resolves(ws, member, feature) {
                let message = format!(
                    "Unknown Cargo feature '{feature}' for package '{start}' in cargo.features. \
                     Choose a feature defined by '{start}' or remove the entry."
                );
                out.push(scan::config_finding_about(
                    input.anchor,
                    input.anchor.option_key_line("cargo", "features"),
                    format!("unknown feature: {start}/{feature}"),
                    &message,
                ));
            }
        }
        starts.push((start.as_str(), member));
    }
    starts
}

fn resolves(ws: &Workspace, member: &Member, feature: &str) -> bool {
    let Some((alias, requested)) = feature.split_once('/') else {
        return declared(member, feature);
    };
    // A lockfile cannot prove which features an external dependency exposes.
    let weak = alias.ends_with('?');
    member.edges.iter().any(|edge| {
        edge.alias == alias.strip_suffix('?').unwrap_or(alias)
            && (!weak || edge.optional)
            && ws.local(edge)
            && declared(&ws.members[&edge.name], requested)
    })
}

fn declared(member: &Member, feature: &str) -> bool {
    member.features.contains_key(feature) || implicit(member, feature)
}

fn implicit(member: &Member, feature: &str) -> bool {
    member
        .edges
        .iter()
        .any(|edge| edge.optional && edge.alias == feature)
        && !member
            .features
            .values()
            .flatten()
            .any(|item| item.strip_prefix("dep:") == Some(feature))
}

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
            } else if let Some(lock) = &ws.lock {
                match lock.external(&name, member, edge, &mut nodes) {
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
        } else if implicit(member, &feature) {
            pending.push(format!("dep:{feature}"));
        }
        if let Some((alias, _)) = feature.split_once('/') {
            if !alias.ends_with('?') {
                pending.push(format!("dep:{alias}"));
                // Cargo 1.97 and 1.100 request the namesake feature only for
                // an optional dependency. A required edge just forwards.
                if member.features.contains_key(alias)
                    && member.edges.iter().any(|e| e.optional && e.alias == alias)
                {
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
