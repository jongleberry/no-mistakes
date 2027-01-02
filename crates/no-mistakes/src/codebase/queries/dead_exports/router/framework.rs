use super::super::super::{reverse::ReverseAnalysis, shared::Target};
use super::{module, ROUTE_EXTENSIONS};
use crate::codebase::package_deps::{dependency_entries_from_source_store, ALL_DEPENDENCY_FIELDS};
use crate::codebase::ts_resolver::normalize_path;
use crate::codebase::ts_source::facts::router::Flat;
use std::path::{Path, PathBuf};

pub(super) struct App {
    pub base: PathBuf,
    pub config: Option<PathBuf>,
    pub remix: bool,
}

// A workspace can supply the build tool. Only the owning package supplies
// configuration and the app directory.
pub(super) fn detect(target: &Target, analysis: &ReverseAnalysis) -> Option<App> {
    let mut manifests = target
        .abs_file
        .ancestors()
        .skip(1)
        .take_while(|dir| dir.starts_with(&target.root))
        .map(|dir| dir.join("package.json"))
        .filter(|path| target.visible_files().contains(path));
    let manifest = manifests.next()?;
    let base = manifest.parent()?.to_path_buf();
    let config = module(target, &base, "react-router.config");
    let remix_config = module(target, &base, "remix.config");
    let dependencies = |path: &Path| {
        dependency_entries_from_source_store(path, ALL_DEPENDENCY_FIELDS, &target.sources)
    };
    let own = dependencies(&manifest);
    let has = |name: &str| own.iter().any(|dep| dep.name == name);
    let vite_config = module(target, &base, "vite.config").filter(|path| {
        analysis
            .facts
            .get(path)
            .and_then(|f| f.router.as_ref())
            .is_some_and(|c| c.remix_plugin)
    });
    let remix = has("@remix-run/dev")
        || (has("@remix-run/react") && (remix_config.is_some() || vite_config.is_some()));
    if remix && config.is_none() && !has("@react-router/dev") {
        return Some(App {
            base,
            config: remix_config.or(vite_config),
            remix: true,
        });
    }
    if config.is_none() && !has("@react-router/dev") {
        let routes = module(target, &base.join("app"), "routes")?;
        let imported = analysis.facts.get(&routes).is_some_and(|f| {
            f.imports
                .iter()
                .any(|i| i.specifier == "@react-router/dev/routes" && !i.re_export)
        });
        if !imported
            && !manifests.any(|p| {
                dependencies(&p)
                    .iter()
                    .any(|dep| dep.name == "@react-router/dev")
            })
        {
            return None;
        }
    }
    Some(App {
        base,
        config,
        remix: false,
    })
}

pub(super) fn matches_flat(target: &Target, app: &Path, flat: &Flat) -> Option<bool> {
    if flat.root_unknown {
        return None;
    }
    let root = normalize_path(&app.join(flat.root.as_deref().unwrap_or("routes")));
    let file = &target.abs_file;
    let Ok(rel) = file.strip_prefix(&root) else {
        return Some(false);
    };
    let entry = match rel.components().count() {
        1 => {
            if !file
                .extension()
                .and_then(|e| e.to_str())
                .is_some_and(|e| ROUTE_EXTENSIONS.contains(&e))
            {
                return Some(false);
            }
            file.as_path()
        }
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
    if flat.ignored_unknown {
        return None;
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
