use super::rust::scan_in_modules;
use super::rust_aliases::{IncompleteResolution, ModuleUseIndex};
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
        failures: &mut Vec<String>,
    ) {
        let mut index =
            ModuleUseIndex::build(path, &facts.module, RustModuleRootKind::TargetRoot, load);
        for (_, error) in &index.failures {
            failures.push(error.clone());
        }
        for (file, prefix) in index.locations.drain(..) {
            self.files
                .entry(file)
                .or_default()
                .push((self.targets.len(), prefix));
        }
        self.targets.push(index);
    }

    pub fn add_unmounted(
        &mut self,
        path: &Path,
        facts: &RustFileFacts,
        kind: RustModuleRootKind,
        reason: String,
        load: RustModuleFactsLoader<'_>,
    ) {
        if self.files.contains_key(path) {
            return;
        }
        let mut index = ModuleUseIndex::build(path, &facts.module, kind, load);
        index.enclosing_error = Some(IncompleteResolution::Enclosing(reason));
        self.files
            .insert(path.to_owned(), vec![(self.targets.len(), Vec::new())]);
        self.targets.push(index);
    }

    pub fn scan(
        &self,
        display: &str,
        path: &Path,
        facts: &RustFileFacts,
        options: &Options,
        gap: &mut Option<String>,
    ) -> Option<Result<Vec<RuleFinding>, String>> {
        let contexts: Vec<_> = self
            .files
            .get(path)?
            .iter()
            .map(|(target, prefix)| (&self.targets[*target], prefix.as_slice()))
            .collect();
        Some(
            scan_in_modules(display, facts, &contexts, gap)
                .map(|raw| filter_findings(raw, options)),
        )
    }
}
