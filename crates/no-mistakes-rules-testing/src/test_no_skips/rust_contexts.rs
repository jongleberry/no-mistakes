use super::rust::scan_in_modules;
use super::rust_aliases::ModuleUseIndex;
use super::rust_children::ModuleStep;
use super::{
    filter_findings, Options, RuleFinding, RustFileFacts, RustModuleFactsLoader, RustModuleRootKind,
};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

/// A physical file can be mounted at several logical paths, even within one target.
#[derive(Default)]
pub struct RustModuleContexts {
    targets: Vec<ModuleUseIndex>,
    files: HashMap<PathBuf, Vec<(usize, Vec<ModuleStep>)>>,
}

impl RustModuleContexts {
    pub fn add_target(
        &mut self,
        path: &Path,
        facts: &RustFileFacts,
        load: RustModuleFactsLoader<'_>,
    ) {
        let mut index =
            ModuleUseIndex::build(path, &facts.module, RustModuleRootKind::TargetRoot, load);
        for (file, prefix) in index.locations.drain(..) {
            self.files
                .entry(file)
                .or_default()
                .push((self.targets.len(), prefix));
        }
        self.targets.push(index);
    }

    pub fn scan(
        &self,
        display: &str,
        path: &Path,
        facts: &RustFileFacts,
        options: &Options,
    ) -> Option<Result<Vec<RuleFinding>, String>> {
        let contexts: Vec<_> = self
            .files
            .get(path)?
            .iter()
            .map(|(target, prefix)| (&self.targets[*target], prefix.as_slice()))
            .collect();
        Some(scan_in_modules(display, facts, &contexts).map(|raw| filter_findings(raw, options)))
    }
}
