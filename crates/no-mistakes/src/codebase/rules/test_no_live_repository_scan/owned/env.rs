//! Which `process.env` variables are only ever set to an owned temp root.
mod lifecycle;

use super::super::provenance::GlobWrite;
use super::path_provenance;
use crate::codebase::dependencies::graph::TsFactLookup;
use crate::codebase::ts_source::module_facts::arguments::{PathAnchor, PathOrigin};
use crate::config::v2::schema::StringOrList;
use crate::config::v2::NoMistakesConfig;
use crate::fx::{FxHashMap, FxHashSet};
use std::path::{Path, PathBuf};
#[derive(Default)]
pub(super) struct EnvWrites {
    /// A write this pass cannot attribute to a variable, or a file it cannot read.
    poisoned: bool,
    locally_poisoned: bool,
    /// Per variable: whether every write anywhere is an owned temp root.
    owned: FxHashMap<String, bool>,
    // A directory name may contain wildcard characters literally. Only glob callers
    // need to reject a fixture reached after such a component.
    late_fixture: [FxHashMap<String, GlobWrite>; 2],
}

impl EnvWrites {
    pub(super) fn new(
        facts: &dyn TsFactLookup,
        graph_files: &[PathBuf],
        relevant_files: &FxHashSet<PathBuf>,
        root: &Path,
        config: &NoMistakesConfig,
        fixture_dirs: &[String],
        selected_configs: Option<&FxHashSet<PathBuf>>,
    ) -> Self {
        let mut writes = Self::default();
        let mut reset_names: Option<FxHashSet<String>> = None;
        // A file with no path facts was outside the rule's scope; a file whose
        // facts failed to build may hide writes.
        for file in graph_files
            .iter()
            .filter(|file| relevant_files.contains(*file))
        {
            let Some(ts) = facts.get_ts_facts(file) else {
                continue;
            };
            if ts
                .module_bindings
                .as_deref()
                .is_none_or(|module| module.path_provenance.is_none())
            {
                continue;
            }
            let provenance = path_provenance(ts);
            let runner_config = selected_configs.is_none_or(|configs| configs.contains(file));
            writes.poisoned |= provenance.is_none_or(|found| found.env_unknown_write);
            writes.locally_poisoned |= provenance.is_none_or(|found| found.env_opaque_write)
                || (runner_config && provenance.is_some_and(|found| found.opaque_config_key));
            writes.poisoned |=
                runner_config && provenance.is_some_and(|found| found.opaque_config_key);
            let cleanup = provenance.map(|found| lifecycle::CleanupProof::new(found, fixture_dirs));
            if let (Some(found), Some(cleanup)) = (provenance, &cleanup) {
                cleanup.constrain_resets(found, &mut reset_names);
            }
            for write in provenance.iter().flat_map(|found| &found.env_writes) {
                for node in [true, false] {
                    for atom in write.origin.atoms() {
                        if atom.anchor == PathAnchor::Temp || !owned_origin(atom, fixture_dirs) {
                            continue;
                        }
                        let directory =
                            super::super::provenance::module_pattern(atom, file, node, root);
                        if directory.is_none()
                            && atom
                                .fixed_components(true)
                                .any(|part| fixture_dirs.contains(part))
                        {
                            continue;
                        }
                        writes.late_fixture[usize::from(node)]
                            .entry(write.name.clone())
                            .or_insert_with(|| GlobWrite {
                                file: file.clone(),
                                line: write.line,
                                directory,
                            });
                        break;
                    }
                }
                let entry = writes.owned.entry(write.name.clone()).or_insert(true);
                *entry &= owned_origin(&write.origin, fixture_dirs)
                    || cleanup
                        .as_ref()
                        .is_some_and(|proof| proof.paired_cleanup(write));
            }
        }
        if let Some(allowed) = reset_names {
            for (name, owned) in &mut writes.owned {
                *owned &= allowed.contains(name);
            }
        }
        let json_poison = json_configs_poison(root, config);
        writes.poisoned |= json_poison;
        writes.locally_poisoned |= json_poison;
        writes
    }

    pub(super) fn late_fixture(
        &self,
        name: &str,
        site: &crate::codebase::dependencies::graph::ResolvedCallSite,
    ) -> Option<&GlobWrite> {
        self.late_fixture[usize::from(super::super::enumerators::uses_node_glob_syntax(site))]
            .get(name)
    }

    pub(super) fn local_known(&self) -> bool {
        !self.locally_poisoned
    }

    pub(super) fn all_owned(&self, name: &str) -> bool {
        !self.poisoned && self.owned.get(name).copied().unwrap_or(false)
    }
}

pub(in super::super) use lifecycle::{cleanup_read, dominated};

pub(in super::super) fn owned_origin(origin: &PathOrigin, fixture_dirs: &[String]) -> bool {
    if !origin.alternatives.is_empty() {
        return origin
            .atoms()
            .iter()
            .all(|atom| owned_origin(atom, fixture_dirs));
    }
    if origin.anchor == PathAnchor::Temp {
        return origin.root_tails.is_empty()
            && !origin.segments.iter().any(|segment| segment == "..");
    }
    origin
        .fixed_components(false)
        .any(|segment| fixture_dirs.iter().any(|dir| dir == segment))
}

pub(in super::super) fn json_configs_poison(root: &Path, config: &NoMistakesConfig) -> bool {
    let mut paths = config
        .tests
        .vitest
        .configs
        .as_ref()
        .map(StringOrList::values)
        .unwrap_or_default()
        .into_iter()
        .map(|value| crate::config::resolve(root, Path::new(&value)))
        .collect::<Vec<_>>();
    for name in [
        "vitest.workspace.json",
        "vitest.workspace.jsonc",
        "vitest.projects.json",
        "vitest.projects.jsonc",
    ] {
        paths.push(crate::config::resolve(root, Path::new(name)));
    }
    paths.into_iter().any(|path| json_file_poisons(&path))
}

pub(in super::super) fn json_file_poisons(path: &Path) -> bool {
    if !matches!(
        path.extension().and_then(|extension| extension.to_str()),
        Some("json" | "jsonc")
    ) {
        return false;
    }
    match std::fs::read_to_string(path) {
        Ok(source) => json_text_poisons(&source),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => false,
        Err(_) => true,
    }
}

pub(in super::super) fn json_text_poisons(source: &str) -> bool {
    match jsonc_parser::parse_to_serde_value(source, &jsonc_parser::ParseOptions::default()) {
        Ok(Some(value)) => contains_unstub(&value),
        Ok(None) => false,
        Err(_) => true,
    }
}

fn contains_unstub(value: &serde_json::Value) -> bool {
    match value {
        serde_json::Value::Object(map) => {
            map.keys()
                .any(|key| matches!(key.as_str(), "unstubEnvs" | "unstubAllEnvs"))
                || map.values().any(contains_unstub)
        }
        serde_json::Value::Array(items) => items.iter().any(contains_unstub),
        _ => false,
    }
}

#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
mod tests;
