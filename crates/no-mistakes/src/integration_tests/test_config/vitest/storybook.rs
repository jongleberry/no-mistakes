//! The addon replaces Vitest's ordinary test globs for this project only.
use super::{shared, Options};
use crate::codebase::ts_resolver::{normalize_path, ImportResolution};
use crate::integration_tests::{
    runner_config::{read_request_source, record_vitest_pattern_gap, with_program},
    types::{ModuleNameMapping, VitestSetupDependency, VitestSetupField},
};
use std::path::{Path, PathBuf};
mod aliases;
mod stories;
mod tags;

#[derive(Clone)]
pub(super) enum Directory {
    Config(PathBuf),
    Cwd(PathBuf),
}

#[derive(Clone)]
pub(super) struct Plugins {
    pub(super) calls: Vec<Plugin>,
    pub(super) optional: bool,
}

// Vite concatenates plugin arrays. A guaranteed call in either array
// prevents ordinary Vitest discovery even if the other array is optional.
pub(super) fn join(base: Option<Plugins>, next: Option<Plugins>) -> Option<Plugins> {
    match (base, next) {
        (Some(mut base), Some(next)) => {
            base.calls.extend(next.calls);
            base.optional &= next.optional;
            Some(base)
        }
        (base, next) => base.or(next),
    }
}

#[derive(Clone)]
pub(super) struct Plugin {
    pub(super) config: PathBuf,
    pub(super) directory: Option<Directory>,
    pub(super) uncertain_tags: bool,
}

impl Plugin {
    pub(super) fn apply(
        &self,
        options: &mut Options,
        base: &Path,
        cwd: &Path,
        root: &Path,
        discovery: Option<&Path>,
        resolver: &dyn ImportResolution,
    ) -> (Vec<String>, bool, Vec<ModuleNameMapping>) {
        let gap = || record_vitest_pattern_gap(&self.config, "Storybook stories");
        let Some(directory) = &self.directory else {
            gap();
            return (vec![], true, vec![]);
        };
        let dir = normalize_path(&match directory {
            Directory::Config(path) => base.join(path),
            Directory::Cwd(path) => cwd.join(path),
        });
        if !dir.starts_with(root) {
            gap();
            return (vec![], true, vec![]);
        }
        let entry = |stem| {
            ["ts", "tsx", "js", "jsx", "mts", "mjs", "cts", "cjs"]
                .into_iter()
                .map(|ext| dir.join(format!("{stem}.{ext}")))
                .find(|path| {
                    resolver.visible_files().map_or_else(
                        || read_request_source(path).is_ok(),
                        |files| files.contains_visible(path),
                    )
                })
        };
        let Some(main) = entry("main") else {
            gap();
            return (vec![], true, vec![]);
        };
        let preview = entry("preview");
        let (patterns, incomplete, aliases) = read_request_source(&main)
            .and_then(|source| {
                with_program(&main, &source, |program, source| {
                    let (patterns, incomplete) = stories::patterns(program, source, &dir, root);
                    let aliases = aliases::extract(program, source, &main, resolver);
                    (patterns, incomplete, aliases)
                })
            })
            .unwrap_or_else(|_| (vec![], true, vec![]));
        if incomplete {
            gap();
        }
        let (patterns, uncertain) =
            tags::discover(root, patterns, discovery, preview.as_deref(), resolver);
        if self.uncertain_tags || uncertain {
            record_vitest_pattern_gap(&self.config, "Storybook test tags");
        }
        let setups = options.setup_files.get_or_insert_default();
        for path in std::iter::once(main).chain(preview) {
            setups.push(self.setup(&path, base));
        }
        (patterns, incomplete, aliases)
    }

    // Both entries are loaded by the addon before the project runs its stories.
    fn setup(&self, path: &Path, base: &Path) -> VitestSetupDependency {
        VitestSetupDependency {
            field: VitestSetupField::SetupFiles,
            specifier: Some(no_mistakes_invocation::RepoPath::slash_os_display(path)),
            dynamic_expression: None,
            needs_final_catalog_reparse: false,
            unresolved_config_extends: None,
            config_extends_provenance: false,
            resolved_path: None,
            resolution_base: base.to_owned(),
            declaration_path: self.config.clone(),
            declaration_line: 1,
            trigger_paths: [path.to_owned()].into(),
            resolver_candidate_paths: Default::default(),
            conservative_specifiers: Default::default(),
            transitive_trigger_paths: Default::default(),
        }
    }
}
