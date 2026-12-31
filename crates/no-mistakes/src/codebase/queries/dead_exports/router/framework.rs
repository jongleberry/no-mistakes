use super::super::super::{reverse::ReverseAnalysis, shared::Target};
use super::module;
use crate::codebase::package_deps::{dependency_entries_from_source_store, ALL_DEPENDENCY_FIELDS};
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
    let remix = has("@remix-run/dev")
        || (has("@remix-run/react")
            && (remix_config.is_some()
                || module(target, &base, "vite.config")
                    .and_then(|path| analysis.facts.get(&path)?.router.as_ref())
                    .is_some_and(|c| c.remix_plugin)));
    if remix && config.is_none() && !has("@react-router/dev") {
        return Some(App {
            base,
            config: remix_config,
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
