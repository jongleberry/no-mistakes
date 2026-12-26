use super::rust_children::ModuleStep;
use super::rust_mod_files::{
    load_external_module, normalize_module_path, LoadContext, ModuleScope, RustModuleFacts,
    RustModuleFactsLoader,
};
use super::rust_mod_paths::RustModuleRootKind;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum IncompleteResolution {
    Enclosing(String),
    UnresolvedModule(String),
    GlobDepthLimit(usize),
    ExternalGlob(String),
}

impl IncompleteResolution {
    pub(super) fn into_message(self) -> String {
        match self {
            Self::Enclosing(reason) => reason,
            Self::UnresolvedModule(module) => {
                format!("cannot resolve Rust test attribute through missing module `{module}`")
            }
            Self::GlobDepthLimit(limit) => format!(
                "cannot resolve Rust test attribute: glob re-export chain exceeds depth limit ({limit})"
            ),
            Self::ExternalGlob(target) => {
                format!("cannot resolve Rust test attribute through external glob `{target}::*`")
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum TestPathResolution {
    Test,
    NotTest,
    Incomplete(IncompleteResolution),
}

#[derive(Default)]
pub(super) struct ModuleUseIndex {
    pub(super) enclosing_error: Option<IncompleteResolution>,
    pub(super) locations: Vec<(PathBuf, Vec<ModuleStep>)>,
    pub(super) failures: Vec<(Vec<ModuleStep>, String)>,
    pub(super) modules: HashMap<Vec<ModuleStep>, ModuleScope>,
}

impl ModuleUseIndex {
    pub(super) fn missing_scope(
        &self,
        head: &str,
        current: &[ModuleStep],
    ) -> Option<&IncompleteResolution> {
        self.enclosing_error
            .as_ref()
            .filter(|_| head == "crate" || (head == "super" && current.is_empty()))
    }

    pub(super) fn build(
        root_file: &Path,
        root_facts: &RustModuleFacts,
        root_kind: RustModuleRootKind,
        load_facts: RustModuleFactsLoader<'_>,
    ) -> Self {
        let normalized_root = normalize_module_path(root_file);
        let mut index = Self::default();
        let mut active_files = HashSet::from([normalized_root.clone()]);
        let ctx = LoadContext {
            current_file: &normalized_root,
            inline_mod_trail: &[],
            allow_root_fallback: root_kind == RustModuleRootKind::Standalone,
            is_dir_root_file: root_kind == RustModuleRootKind::TargetRoot,
        };
        index.collect_module(Vec::new(), &ctx, root_facts, load_facts, &mut active_files);
        index
    }

    fn collect_module(
        &mut self,
        mod_path: Vec<ModuleStep>,
        ctx: &LoadContext<'_>,
        facts: &RustModuleFacts,
        load_facts: RustModuleFactsLoader<'_>,
        active_files: &mut HashSet<PathBuf>,
    ) {
        if ctx.inline_mod_trail.is_empty() {
            self.locations
                .push((ctx.current_file.to_owned(), mod_path.clone()));
        }
        self.modules.insert(mod_path.clone(), facts.scope.clone());
        for (step, inner) in &facts.inline_mods {
            let mut child = mod_path.clone();
            child.push(step.clone());
            let mut child_trail = ctx.inline_mod_trail.to_vec();
            child_trail.push(step.ident.clone());
            let child_ctx = LoadContext {
                inline_mod_trail: &child_trail,
                ..*ctx
            };
            self.collect_module(child, &child_ctx, inner, load_facts, active_files);
        }
        for module in &facts.external_mods {
            let mut child = mod_path.clone();
            child.push(ModuleStep::new(module.ident.clone(), module.item));
            match load_external_module(ctx, module, load_facts, active_files) {
                Ok(Some(loaded)) => {
                    let child_ctx = LoadContext {
                        current_file: &loaded.path,
                        inline_mod_trail: &[],
                        allow_root_fallback: false,
                        is_dir_root_file: loaded.is_dir_root,
                    };
                    active_files.insert(loaded.path.clone());
                    self.collect_module(
                        child,
                        &child_ctx,
                        &loaded.facts.module,
                        load_facts,
                        active_files,
                    );
                    active_files.remove(&loaded.path);
                }
                unavailable => {
                    // A broken branch must not invalidate independent selected modules.
                    if let Err(message) = unavailable {
                        self.failures.push((child.clone(), message));
                    }
                }
            }
        }
    }
}

pub(super) fn known_test(segs: &[String]) -> bool {
    let refs: Vec<&str> = segs.iter().map(String::as_str).collect();
    matches!(
        refs.as_slice(),
        ["test"]
            | ["core", "prelude", "v1", "test"]
            | ["tokio", "test"]
            | ["async_std", "test"]
            | ["actix_rt", "test"]
            | ["rstest"]
            | ["rstest", "rstest"]
    )
}

pub(super) fn known_external_glob_prefix(prefix: &[String]) -> bool {
    let refs: Vec<&str> = prefix.iter().map(String::as_str).collect();
    matches!(
        refs.as_slice(),
        ["core", "prelude", "v1"] | ["tokio"] | ["async_std"] | ["actix_rt"] | ["rstest"]
    )
}

pub(super) fn is_builtin_non_test_attr(segs: &[String]) -> bool {
    matches!(
        segs,
        [single]
            if matches!(
                single.as_str(),
                "doc"
                    | "allow"
                    | "warn"
                    | "deny"
                    | "forbid"
                    | "expect"
                    | "inline"
                    | "cold"
                    | "must_use"
                    | "deprecated"
                    | "track_caller"
                    | "should_panic"
                    | "no_mangle"
                    | "export_name"
                    | "link_name"
                    | "link_section"
                    | "target_feature"
                    | "automatically_derived"
            )
    )
}
