use super::rust_mod_files::{
    load_external_module, normalize_module_path, LoadContext, ModuleScope, RustModuleFacts,
    RustModuleFactsLoader,
};
use super::rust_mod_paths::is_root_dir_file;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum IncompleteResolution {
    UnresolvedModule(String),
    GlobDepthLimit(usize),
}

impl IncompleteResolution {
    pub(super) fn into_message(self) -> String {
        match self {
            Self::UnresolvedModule(module) => {
                format!("cannot resolve Rust test attribute through missing module `{module}`")
            }
            Self::GlobDepthLimit(limit) => format!(
                "cannot resolve Rust test attribute: glob re-export chain exceeds depth limit ({limit})"
            ),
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
    pub(super) modules: HashMap<Vec<String>, ModuleScope>,
    pub(super) unresolved_modules: HashSet<Vec<String>>,
}

impl ModuleUseIndex {
    pub(super) fn build(
        root_file: &Path,
        root_facts: &RustModuleFacts,
        load_facts: RustModuleFactsLoader<'_>,
    ) -> Result<Self, String> {
        let normalized_root = normalize_module_path(root_file);
        let mut index = Self::default();
        let mut active_files = HashSet::from([normalized_root.clone()]);
        let ctx = LoadContext {
            current_file: &normalized_root,
            inline_mod_trail: &[],
            is_root_file: true,
            is_dir_root_file: is_root_dir_file(&normalized_root),
        };
        index.collect_module(Vec::new(), &ctx, root_facts, load_facts, &mut active_files)?;
        Ok(index)
    }

    fn collect_module(
        &mut self,
        mod_path: Vec<String>,
        ctx: &LoadContext<'_>,
        facts: &RustModuleFacts,
        load_facts: RustModuleFactsLoader<'_>,
        active_files: &mut HashSet<PathBuf>,
    ) -> Result<(), String> {
        self.modules.insert(mod_path.clone(), facts.scope.clone());
        for (ident, inner) in &facts.inline_mods {
            let mut child = mod_path.clone();
            child.push(ident.clone());
            let mut child_trail = ctx.inline_mod_trail.to_vec();
            child_trail.push(ident.clone());
            let child_ctx = LoadContext {
                inline_mod_trail: &child_trail,
                ..*ctx
            };
            self.collect_module(child, &child_ctx, inner, load_facts, active_files)?;
        }
        for module in &facts.external_mods {
            let mut child = mod_path.clone();
            child.push(module.ident.clone());
            if let Some(loaded) = load_external_module(ctx, module, load_facts, active_files)? {
                let child_ctx = LoadContext {
                    current_file: &loaded.path,
                    inline_mod_trail: &[],
                    is_root_file: false,
                    is_dir_root_file: loaded.is_dir_root,
                };
                active_files.insert(loaded.path.clone());
                let res = self.collect_module(
                    child,
                    &child_ctx,
                    &loaded.facts.module,
                    load_facts,
                    active_files,
                );
                active_files.remove(&loaded.path);
                res?;
            } else {
                self.unresolved_modules.insert(child);
            }
        }
        Ok(())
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
