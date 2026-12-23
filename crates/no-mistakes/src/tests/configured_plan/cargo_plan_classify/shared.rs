//! Triggers that do not come from one file's own package: statically written
//! reads of a changed file, and uncertain files that several packages compile.
use super::narrowing::Narrowing;
use super::scope::reaches_configured;
use super::{owner_pkg_dir, reasons, record_pkg_trigger, CargoTriggerContext};
use crate::tests::plan::relative_path;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

type Triggers = BTreeMap<PathBuf, (String, Vec<PathBuf>)>;

impl CargoTriggerContext<'_> {
    /// Names the read for each uncertain file that statically reads a changed
    /// file. Returns those files, which need no further classification.
    pub(in super::super) fn static_read_triggers(
        &self,
        uncertain: &BTreeSet<&PathBuf>,
        changed: &BTreeSet<PathBuf>,
        triggers: &mut Triggers,
    ) -> BTreeSet<PathBuf> {
        let mut found = BTreeSet::new();
        if self.facts.workspace_deps.dependency_overrides {
            return found;
        }
        for &file in uncertain.iter().filter(|file| !changed.contains(**file)) {
            let reads = self.facts.static_reads.get(file);
            let read = reads.and_then(|reads| reads.iter().find(|(t, _)| changed.contains(t)));
            let Some((target, line)) = read else {
                continue;
            };
            // An unconfigured owner selects the configured suite instead.
            let Some(owner) = owner_pkg_dir(self.facts, self.view, file) else {
                continue;
            };
            let reason = format!(
                "`{}` reads `{}` at line {line}",
                relative_path(self.root, file),
                relative_path(self.root, target),
            );
            self.record_dependents(owner, reason, triggers);
            found.insert(file.clone());
        }
        found
    }

    /// A file that several packages compile counts for each of them.
    pub(in super::super) fn shared_triggers(
        &self,
        narrowing: &Narrowing<'_>,
        triggers: &mut Triggers,
    ) {
        if self.facts.workspace_deps.dependency_overrides {
            return;
        }
        let mut files: Vec<&PathBuf> = self.facts.shared_uncertainties.keys().collect();
        files.sort_unstable();
        for file in files {
            let owners = self.facts.shared_owners(file);
            if narrowing.kept_because.is_none() && !narrowing.reaches(file, owners) {
                continue;
            }
            for owner in owners {
                if !reaches_configured(self.facts, self.view, owner) {
                    continue;
                }
                if let Some(reason) = self.shared_reason(file) {
                    self.record_dependents(owner.clone(), reason, triggers);
                }
            }
        }
    }

    fn shared_reason(&self, file: &Path) -> Option<String> {
        let item = reasons::uncertainty(self.facts, file)?;
        let reason = reasons::reason(self.root, file, item);
        Some(format!("{reason}; several Cargo packages compile it"))
    }

    fn record_dependents(&self, owner: PathBuf, reason: String, triggers: &mut Triggers) {
        let dependents = self.facts.workspace_deps.transitive_dependents(&owner);
        record_pkg_trigger(triggers, owner, reason, dependents);
    }
}
