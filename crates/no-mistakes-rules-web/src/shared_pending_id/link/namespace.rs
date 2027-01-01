//! Namespace import and re-export resolution for `Link`.

use super::super::facts::{Export, FilePendingFacts};
use super::{Key, Link};
use no_mistakes_core::fx::FxHashSet;
use std::path::{Path, PathBuf};

impl Link<'_> {
    pub(super) fn namespace(
        &self,
        file: &Path,
        name: &str,
        seen: &mut FxHashSet<Key>,
    ) -> Option<PathBuf> {
        if !seen.insert((file.to_path_buf(), name.to_owned())) {
            return None;
        }
        let facts = self.file(file)?;
        if let Some((spec, imported)) = namespace_import(facts, name) {
            return self.follow_namespace_reexport(file, spec, imported, seen);
        }
        facts
            .stars
            .iter()
            .find_map(|spec| self.namespace(&self.resolve_module(file, spec)?, name, seen))
    }

    fn follow_namespace_reexport(
        &self,
        file: &Path,
        spec: &str,
        imported: &str,
        seen: &mut FxHashSet<Key>,
    ) -> Option<PathBuf> {
        let module = self.resolve_module(file, spec)?;
        if imported == "*" {
            Some(module)
        } else {
            self.namespace(&module, imported, seen)
        }
    }
}

fn namespace_import<'a>(facts: &'a FilePendingFacts, name: &str) -> Option<(&'a str, &'a str)> {
    match facts.exports.get(name)? {
        Export::Namespace(spec) => Some((spec, "*")),
        Export::From(spec, imported) => Some((spec, imported)),
        Export::Local(local) => facts
            .imports
            .get(local)
            .map(|(spec, imported)| (spec.as_str(), imported.as_str())),
    }
}
