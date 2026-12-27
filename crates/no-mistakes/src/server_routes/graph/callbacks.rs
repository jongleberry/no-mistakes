use super::FileFacts;
use crate::server_routes::{normalize::join_paths_for_matching, Framework};
use no_mistakes_ts_analysis::server_routes_extract::model::RegisterCallback;
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;

/// Only an exported receiver under a known autoload directory provides
/// cross-file evidence that a parameter's register call belongs to Fastify.
pub(super) fn resolve(files: &mut HashMap<PathBuf, FileFacts>) {
    let directories: HashSet<_> = files
        .values()
        .flat_map(|file| file.autoloads.iter().filter_map(|load| load.dir.clone()))
        .collect();
    for (path, file) in files {
        if file.register_callbacks.is_empty() {
            continue;
        }
        let receiver = file.plugin_receiver.clone().filter(|_| {
            path.ancestors()
                .skip(1)
                .any(|dir| directories.contains(dir))
        });
        for callback in std::mem::take(&mut file.register_callbacks) {
            apply(file, callback, receiver.as_deref());
        }
    }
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
        file.register_omissions.push(callback.line);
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

pub(super) fn omissions<'a>(
    file: &'a FileFacts,
    root: &'a std::path::Path,
    path: &'a std::path::Path,
) -> impl Iterator<Item = super::Diagnostic> + 'a {
    file.register_omissions.iter().map(move |&line| {
        let file = super::relative_string(root, path);
        super::Diagnostic {
            severity: super::Severity::Warning,
            affected_files: [file.clone()].into(),
            file,
            line,
            message: "Cannot resolve Fastify register prefix".into(),
        }
    })
}

pub(super) fn affected_files(
    root: &std::path::Path,
    path: &std::path::Path,
    message: &str,
) -> std::collections::BTreeSet<String> {
    if message == no_mistakes_ts_analysis::server_routes_extract::model::UNRESOLVED_ROUTE {
        [super::relative_string(root, path)].into()
    } else {
        Default::default()
    }
}
