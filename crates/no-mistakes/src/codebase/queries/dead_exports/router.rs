use super::super::{reverse::ReverseAnalysis, shared::Target};
mod framework;
use crate::codebase::ts_resolver::normalize_path;
use crate::codebase::ts_source::facts::router::{Config, Directory, Flat};
use crate::codebase::ts_symbols::Export;
use std::path::{Path, PathBuf};

const ROUTE_EXTENSIONS: &[&str] = &["js", "jsx", "ts", "tsx", "md", "mdx"];

#[derive(Clone, Copy)]
enum Module {
    Root,
    Route,
    Server,
    Possible,
    PossibleRoot,
    PossibleServer,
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
        let server = default
            || matches!(name, "handleDataRequest" | "handleError" | "streamTimeout")
            || (!self.remix && name == "unstable_instrumentations");
        if matches!(self.module, Module::Server) {
            return server.then_some("react-router-server-entry");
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
            Module::PossibleRoot if route || name == "Layout" => Some("react-router-unknown"),
            Module::PossibleServer if server => Some("react-router-unknown"),
            _ => None,
        }
    }
}

fn module(target: &Target, base: &Path, stem: &str) -> Option<PathBuf> {
    let extensions: &[&str] = if matches!(stem, "route" | "index") {
        ROUTE_EXTENSIONS
    } else {
        &["js", "jsx", "ts", "tsx", "mjs", "mts"]
    };
    extensions
        .iter()
        .map(|ext| base.join(format!("{stem}.{ext}")))
        .find(|path| target.visible_files().contains(path))
}

fn unknown_consumer(
    file: &Path,
    base: &Path,
    config: Option<&Path>,
    remix: bool,
) -> Option<Consumer> {
    if config == Some(file) || !file.starts_with(base) {
        return None;
    }
    let module = match file.file_stem().and_then(|s| s.to_str()) {
        Some("entry.client") => return None,
        Some("root") => Module::PossibleRoot,
        Some("entry.server") => Module::PossibleServer,
        _ => Module::Possible,
    };
    Some(Consumer { module, remix })
}

pub(super) fn select(target: &Target, analysis: &ReverseAnalysis) -> Option<Consumer> {
    let file = &target.abs_file;
    let framework::App {
        base,
        config,
        remix,
    } = framework::detect(target, analysis)?;
    let read = |p: &Path| analysis.facts.get(p)?.router.as_deref();
    let settings = config.as_deref().and_then(read);
    let consumer = |module| Some(Consumer { module, remix });
    let dir = match (config.as_deref(), settings) {
        (Some(_), None) => Directory::Unknown,
        (_, Some(c)) => c.directory.clone(),
        (None, None) => Directory::Default,
    };
    let app = match dir {
        Directory::Default => normalize_path(&base.join("app")),
        Directory::Known(dir) => normalize_path(&base.join(dir)),
        Directory::Unknown => return unknown_consumer(file, &base, config.as_deref(), remix),
    };
    let use_routes_file = !remix || settings.is_some_and(|c| c.route_config);
    let routes = use_routes_file
        .then(|| module(target, &app, "routes"))
        .flatten();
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
    let plan = if use_routes_file {
        routes.as_deref().and_then(read)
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
    let mut unknown = plan.incomplete || settings.is_some_and(|c| c.incomplete);
    for flat in &plan.flat {
        match framework::matches_flat(target, &app, flat) {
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
