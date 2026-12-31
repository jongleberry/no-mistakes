use super::super::{reverse::ReverseAnalysis, shared::Target};
use crate::codebase::package_deps::{dependency_entries_from_source_store, ALL_DEPENDENCY_FIELDS};
use crate::codebase::ts_resolver::normalize_path;
use crate::codebase::ts_source::facts::router::{Config, Flat};
use crate::codebase::ts_symbols::Export;
use std::path::{Path, PathBuf};

#[derive(Clone, Copy)]
enum Module {
    Root,
    Route,
    Server,
    Possible,
}

pub(super) struct Consumer {
    module: Module,
    remix: bool,
}

impl Consumer {
    // React Router 7.9.6 and Remix 2.17.0: vite/plugin.ts route exports,
    // root-only Layout in components.tsx and ServerEntryModule in build.ts.
    pub(super) fn reason(&self, export: &Export) -> Option<&'static str> {
        if export.is_type_only {
            return None;
        }
        let name = export.name.as_str();
        let default = super::next::is_default_value(export);
        if matches!(self.module, Module::Server) {
            return (default
                || matches!(name, "handleDataRequest" | "handleError" | "streamTimeout")
                || (!self.remix && name == "unstable_instrumentations"))
                .then_some("react-router-server-entry");
        }
        let route = default
            || matches!(
                name,
                "loader"
                    | "action"
                    | "meta"
                    | "links"
                    | "headers"
                    | "ErrorBoundary"
                    | "HydrateFallback"
                    | "clientLoader"
                    | "clientAction"
                    | "handle"
                    | "shouldRevalidate"
            )
            || (!self.remix && matches!(name, "middleware" | "clientMiddleware"));
        match self.module {
            Module::Root if route || name == "Layout" => Some("react-router-root"),
            Module::Route if route => Some("react-router-route"),
            Module::Possible if route => Some("react-router-unknown"),
            _ => None,
        }
    }
}

fn module(target: &Target, base: &Path, stem: &str) -> Option<PathBuf> {
    let extensions: &[&str] = if matches!(stem, "route" | "index") {
        &["js", "jsx", "ts", "tsx", "md", "mdx"]
    } else {
        &["js", "jsx", "ts", "tsx", "mjs", "mts"]
    };
    extensions
        .iter()
        .map(|ext| base.join(format!("{stem}.{ext}")))
        .find(|path| target.visible_files().contains(path))
}

pub(super) fn select(target: &Target, analysis: &ReverseAnalysis) -> Option<Consumer> {
    let file = &target.abs_file;
    let manifest = file
        .ancestors()
        .skip(1)
        .take_while(|p| p.starts_with(&target.root))
        .map(|dir| dir.join("package.json"))
        .find(|p| target.visible_files().contains(p))?;
    let base = manifest.parent()?;
    let deps =
        dependency_entries_from_source_store(&manifest, ALL_DEPENDENCY_FIELDS, &target.sources);
    let has = |name: &str| deps.iter().any(|dep| dep.name == name);
    let remix = !has("@react-router/dev") && (has("@remix-run/dev") || has("@remix-run/react"));
    if !remix && !has("@react-router/dev") && !has("react-router") {
        return None;
    }
    let config = module(
        target,
        base,
        if remix {
            "remix.config"
        } else {
            "react-router.config"
        },
    );
    let read = |p: &Path| analysis.facts.get(p)?.router.as_deref();
    let settings = config.as_deref().and_then(read);
    let app = normalize_path(
        &base.join(
            settings
                .and_then(|c| c.directory.as_deref())
                .unwrap_or("app"),
        ),
    );
    let routes = module(target, &app, "routes");
    let consumer = |module| Some(Consumer { module, remix });
    if !remix && routes.is_none() {
        return None;
    }
    if module(target, &app, "root").as_ref() == Some(file) {
        return consumer(Module::Root);
    }
    if module(target, &app, "entry.server").as_ref() == Some(file) {
        return consumer(Module::Server);
    }
    if routes.as_ref() == Some(file) || module(target, &app, "entry.client").as_ref() == Some(file)
    {
        return None;
    }
    let implicit = Config {
        flat: vec![Flat::default()],
        ..Default::default()
    };
    let plan = if let Some(path) = routes {
        read(&path)
    } else {
        settings.or_else(|| config.is_none().then_some(&implicit))
    };
    let Some(plan) = plan else {
        return file.starts_with(&app).then_some(Consumer {
            module: Module::Possible,
            remix,
        });
    };
    if plan
        .files
        .iter()
        .any(|p| normalize_path(&app.join(p)) == *file)
    {
        return consumer(Module::Route);
    }
    let mut unknown = plan.incomplete;
    for flat in &plan.flat {
        match matches_flat(target, &app, flat) {
            Some(true) => return consumer(Module::Route),
            None => unknown = true,
            _ => {}
        }
    }
    if unknown && file.starts_with(&app) {
        consumer(Module::Possible)
    } else {
        None
    }
}

fn matches_flat(target: &Target, app: &Path, flat: &Flat) -> Option<bool> {
    let root = normalize_path(&app.join(flat.root.as_deref().unwrap_or("routes")));
    let file = &target.abs_file;
    let Ok(rel) = file.strip_prefix(&root) else {
        return Some(false);
    };
    let entry = match rel.components().count() {
        1 => file.as_path(),
        2 => {
            let dir = file.parent()?;
            let selected = module(target, dir, "route").or_else(|| module(target, dir, "index"));
            if selected.as_ref() != Some(file) {
                return Some(false);
            }
            dir
        }
        _ => return Some(false),
    };
    if entry.file_name()?.as_encoded_bytes().starts_with(b".") {
        return Some(false);
    }
    // fs-routes checks the immediate directory entry relative to the app.
    let path = entry.strip_prefix(app).ok()?;
    for pattern in &flat.ignored {
        let glob = globset::GlobBuilder::new(pattern)
            .literal_separator(true)
            .build()
            .ok()?;
        if glob.compile_matcher().is_match(path) {
            return Some(false);
        }
    }
    Some(true)
}
