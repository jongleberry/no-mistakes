use super::{plugins::Registration, FileFacts, ImportResolution};
use crate::server_routes::model::FileFactsMap;
use crate::server_routes::{normalize::join_paths_for_matching, Framework};
use no_mistakes_ts_analysis::server_routes_extract::model::{
    RegisterCallback, UNRESOLVED_RECEIVER, UNRESOLVED_REGISTER, UNRESOLVED_ROUTE,
};
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;

/// A parameter alone does not establish Fastify ownership. Confirm it using
/// the same registration and module evidence for every projection.
pub(super) fn resolve(
    files: &mut FileFactsMap,
    resolver: &dyn ImportResolution,
    unresolved: impl FnMut(
        &std::path::Path,
        &no_mistakes_ts_analysis::server_routes_extract::model::PluginMount,
    ),
) -> Vec<Registration> {
    let targets = super::plugin_exports::resolve(files, resolver);
    let mut owned = autoloaded(files);
    let registrations = super::plugins::registrations(files, targets, &mut owned, unresolved);
    for registration in &registrations {
        let target = &registration.target;
        if registration.source == target.path {
            if let Some(receiver) = &target.receiver {
                files
                    .get_mut(&target.path)
                    .unwrap()
                    .mounted_receivers
                    .insert(receiver.clone());
            }
        }
    }
    for (path, file) in files {
        let owns = |parent: &String| owned.contains(&(path.clone(), parent.clone()));
        if !file.route_parameters.is_empty() {
            // A private helper sharing an anonymous plugin's parameter spelling
            // must not inherit that plugin's mount without a direct call.
            file.route_parameters
                .retain(|key, name| !owns(key) && !owns(name));
            for site in &mut file.routes {
                if let Some(name) = file.route_parameters.get(&site.binding) {
                    site.binding.clone_from(name);
                    if let Some(binding) = file.bindings.get(name) {
                        site.framework = binding.framework;
                    }
                }
            }
        }
        for (parent, line, site) in std::mem::take(&mut file.plugin_routes) {
            if owns(&parent) {
                if let Some(mut site) = site {
                    site.framework = Framework::Fastify;
                    file.routes.push(site);
                } else {
                    file.diagnostics.push((line, UNRESOLVED_ROUTE.into()));
                }
            }
        }
        for callback in std::mem::take(&mut file.register_callbacks) {
            let receiver = owns(&callback.parent).then(|| callback.parent.clone());
            apply(file, callback, receiver.as_deref());
        }
    }
    registrations
}

fn autoloaded(files: &FileFactsMap) -> HashSet<(PathBuf, String)> {
    let mut directories = HashSet::new();
    let mut opaque = HashMap::<_, HashSet<_>>::new();
    for (path, file) in files {
        for load in &file.autoloads {
            if let Some(dir) = &load.dir {
                directories.insert(dir.clone());
            } else if let Some(base) = path.parent() {
                opaque
                    .entry(base.to_owned())
                    .or_default()
                    .insert(path.clone());
            }
        }
    }
    files
        .iter()
        .filter(|(path, file)| {
            file.plugin_receiver.is_some()
                && path.ancestors().skip(1).any(|dir| {
                    directories.contains(dir)
                        || opaque
                            .get(dir)
                            .is_some_and(|hosts| hosts.len() > 1 || !hosts.contains(*path))
                })
        })
        .map(|(path, file)| (path.clone(), file.plugin_receiver.clone().unwrap()))
        .collect()
}

fn apply(file: &mut FileFacts, callback: RegisterCallback, receiver: Option<&str>) {
    let owned = receiver == Some(&callback.parent);
    let start = file.routes.len();
    for nested in callback.nested {
        apply(file, nested, owned.then_some(&callback.child));
    }
    if !file.evidence_only {
        file.routes.extend(callback.routes);
    }
    if !owned {
        return;
    }
    for load in &mut file.autoloads[callback.loads] {
        load.mount_under(
            &callback.child,
            &callback.parent,
            callback.prefix.as_deref(),
        );
    }
    if file.evidence_only {
        return;
    }
    file.diagnostics.extend(callback.diagnostics);
    let Some(prefix) = callback.prefix else {
        file.routes
            .extract_if(start.., |site| site.binding == callback.child)
            .for_each(drop);
        file.diagnostics
            .push((callback.line, UNRESOLVED_REGISTER.into()));
        return;
    };
    file.routes.extend(callback.object_routes);
    for site in &mut file.routes[start..] {
        if site.binding == callback.child {
            site.framework = Framework::Fastify;
            site.raw_path = join_paths_for_matching(&prefix, &site.raw_path);
            site.path.clone_from(&site.raw_path);
            site.binding.clone_from(&callback.parent);
        }
    }
}

pub(super) fn affected_files(
    root: &std::path::Path,
    path: &std::path::Path,
    message: &str,
) -> std::collections::BTreeSet<String> {
    if matches!(
        message,
        UNRESOLVED_ROUTE | UNRESOLVED_REGISTER | UNRESOLVED_RECEIVER
    ) || message.starts_with("Unanalyzable TanStack Start ")
        || message.starts_with("Unanalyzable Next.js metadata route ")
    {
        [super::relative_string(root, path)].into()
    } else {
        Default::default()
    }
}
