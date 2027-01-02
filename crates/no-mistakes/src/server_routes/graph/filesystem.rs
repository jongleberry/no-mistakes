mod paths;
use super::{FileFacts, PreparedServerAnalysis, RouteSite};
use crate::config::resolve;
use crate::server_routes::Framework;
use no_mistakes_ts_analysis::server_routes_extract::model::FilesystemFacts;
use std::path::{Path, PathBuf};

pub(super) fn project(
    prepared: &PreparedServerAnalysis,
    path: &Path,
    facts: &mut FileFacts,
    warnings: &mut Warnings,
) {
    let Some(FilesystemFacts::Handlers {
        kit,
        handlers,
        star_reexport_lines,
    }) = facts.filesystem.as_deref()
    else {
        return;
    };
    let kit = *kit;
    let sources = prepared.session.source_store_for_path(path);
    let visible = |p: &Path| sources.inventory().classification_for_path(p).is_some();
    let Some(root) = path
        .ancestors()
        .skip(1)
        .take_while(|dir| dir.starts_with(&prepared.root))
        .find(|dir| visible(&dir.join("package.json")))
    else {
        return;
    };
    let manifest_path = resolve(root, Path::new("package.json"));
    let Ok(manifest) = sources.parse_json_path(&manifest_path) else {
        warnings.record_message(
            super::relative_string(&prepared.root, &manifest_path),
            1,
            super::relative_string(&prepared.root, path),
            "Cannot read package.json to determine framework endpoint ownership.",
        );
        return;
    };
    let dependency = if kit { "@sveltejs/kit" } else { "astro" };
    if ![
        "dependencies",
        "devDependencies",
        "peerDependencies",
        "optionalDependencies",
    ]
    .iter()
    .any(|field| {
        manifest
            .get(field)
            .and_then(|deps| deps.get(dependency))
            .is_some()
    }) {
        return;
    }
    let configs: &[&str] = if kit {
        &[
            "svelte.config.js",
            "svelte.config.ts",
            "svelte.config.mjs",
            "svelte.config.mts",
        ]
    } else {
        &[
            "astro.config.mjs",
            "astro.config.js",
            "astro.config.ts",
            "astro.config.mts",
        ]
    };
    let config = configs
        .iter()
        .map(|file| resolve(root, Path::new(file)))
        .find(|file| visible(file));
    let (directory, base) = match config {
        None => (if kit { "src/routes" } else { "src" }, ""),
        Some(file) => {
            let settings = prepared
                .facts
                .get(&file)
                .filter(|source| source.parse_error.is_none() && source.operational_error.is_none())
                .and_then(|source| source.server_routes.as_deref())
                .and_then(|routes| routes.filesystem.as_deref());
            let Some(FilesystemFacts::Config { directory, base }) = settings else {
                let file = super::relative_string(&prepared.root, &file);
                let line = match settings {
                    Some(FilesystemFacts::InvalidConfig(line)) => *line,
                    _ => 1,
                };
                warnings.record(file, line, super::relative_string(&prepared.root, path));
                return;
            };
            (directory.as_str(), base.as_str())
        }
    };
    let dir = crate::codebase::ts_resolver::normalize_path(&resolve(root, Path::new(directory)));
    let dir = if kit { dir } else { dir.join("pages") };
    let Ok(relative) = path.strip_prefix(&dir) else {
        return;
    };
    let Some(raw_path) = paths::route(relative, base, kit) else {
        return;
    };
    for line in star_reexport_lines {
        facts.diagnostics.push((
            *line,
            "Cannot determine HTTP methods from `export *` in filesystem endpoint; use explicit named exports or re-exports.".into(),
        ));
    }
    for raw_path in paths::variants(raw_path) {
        for (method, line) in handlers {
            facts.routes.push(RouteSite {
                file: PathBuf::from(path),
                line: *line,
                binding: String::new(),
                method: method.clone(),
                path: raw_path.clone(),
                raw_path: raw_path.clone(),
                query_params: Vec::new(),
                framework: if kit {
                    Framework::SvelteKit
                } else {
                    Framework::Astro
                },
                implicit_head: method == "get",
            });
        }
    }
}

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod tests;

// A filesystem route is already rooted. Mount expansion would strip optional
// parameters as query strings and could attach unrelated router prefixes.
pub(super) fn expand(root: &Path, site: &RouteSite) -> Option<super::ServerRoute> {
    if !matches!(site.framework, Framework::SvelteKit | Framework::Astro) {
        return None;
    }
    let route = site.raw_path.clone();
    Some(super::ServerRoute {
        file: super::relative_string(root, &site.file),
        line: site.line,
        method: site.method.clone(),
        route,
        raw_path: site.raw_path.clone(),
        query_params: Vec::new(),
        framework: site.framework,
        matching_paths: vec![paths::matching(&site.raw_path)],
        implicit_head: site.implicit_head,
    })
}

#[derive(Default)]
pub(super) struct Warnings(std::collections::BTreeMap<String, super::Diagnostic>);

impl Warnings {
    fn record(&mut self, file: String, line: usize, handler: String) {
        self.record_message(
            file,
            line,
            handler,
            "Cannot determine the endpoint directory or base path. No endpoints are listed for this app.",
        );
    }

    fn record_message(&mut self, file: String, line: usize, handler: String, message: &str) {
        self.0
            .entry(file.clone())
            .or_insert_with(|| super::Diagnostic {
                severity: super::Severity::Warning,
                file,
                line,
                message: message.into(),
                affected_files: Default::default(),
            })
            .affected_files
            .insert(handler);
    }

    pub(super) fn apply(self, report: &mut super::ProjectReport) {
        if !self.0.is_empty() {
            report.diagnostics.extend(self.0.into_values());
            report.diagnostics.sort();
        }
    }
}
