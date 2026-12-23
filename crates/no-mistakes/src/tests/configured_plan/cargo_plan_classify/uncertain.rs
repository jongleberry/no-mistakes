//! Unchanged files Cargo cannot judge, and which of them a change can reach.
use super::narrowing::Narrowing;
use super::scope::crate_owner;
use super::{classify_cargo_trigger, CargoTriggerContext, Scan};
use crate::tests::plan::relative_path;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

impl CargoTriggerContext<'_> {
    /// Adds the triggers of those files and returns why any of them kept a
    /// selection wider than Cargo dependencies alone would give.
    pub(in super::super) fn uncertain_triggers(
        &self,
        changed: &[PathBuf],
        deleted: &[PathBuf],
        global: &mut Vec<String>,
        pkg_triggers: &mut BTreeMap<PathBuf, (String, Vec<PathBuf>)>,
    ) -> BTreeSet<String> {
        let facts = self.facts;
        let direct: BTreeSet<&Path> = changed
            .iter()
            .chain(deleted)
            .map(PathBuf::as_path)
            .collect();
        let named: BTreeSet<PathBuf> = direct.iter().map(|path| path.to_path_buf()).collect();
        let mut uncertain: BTreeSet<&PathBuf> = BTreeSet::new();
        let readers = self.uncertain_readers();
        uncertain.extend(readers);
        uncertain.extend(facts.failed.iter().filter(|path| {
            facts.test_module_targets.contains_key(*path) || facts.explicit_test_helper(path)
        }));
        let narrowing = Narrowing::new(self.root, facts, self.view, changed, deleted);
        let packages =
            |path: &Path| -> Vec<PathBuf> { crate_owner(facts, path).into_iter().collect() };
        let reaches = |path: &&PathBuf| narrowing.reaches(path, &packages(path));
        let mut widened = BTreeSet::new();
        match narrowing.kept_because {
            None => {
                uncertain.retain(|path| reaches(path));
                widened.extend(uncertain.iter().filter_map(|path| {
                    let defines = narrowing.kept_for_macro(path, &packages(path))?;
                    Some(format!(
                        "wider selection was retained because a macro in `{}` may read a file",
                        relative_path(self.root, defines),
                    ))
                }));
            }
            Some(why) if !uncertain.iter().all(reaches) => {
                widened.insert(format!("wider selection was retained because {why}"));
            }
            Some(_) => {}
        }
        let read = self.static_read_triggers(&uncertain, &named, pkg_triggers);
        uncertain.retain(|path| !read.contains(path.as_path()));
        self.shared_triggers(&narrowing, pkg_triggers);
        for path in uncertain {
            if direct.contains(path.as_path()) {
                continue;
            }
            let scan = if narrowing.bounded(path) {
                Scan::Bounded
            } else {
                Scan::Unbounded
            };
            classify_cargo_trigger(self, path, false, scan, global, pkg_triggers);
        }
        widened
    }
}
