use super::{DepGraph, GlobImportTarget, ImportKind, ImportTarget, TemplatePrefixTarget};
use std::path::{Path, PathBuf};

#[path = "import_targets_supplemental.rs"]
mod supplemental;
pub(crate) use supplemental::SupplementalImportKind;

impl DepGraph {
    pub(crate) fn injected_targets(&self, file: &Path) -> &[PathBuf] {
        self.import_targets
            .get(file)
            .map_or(&[], |targets| &targets.injected)
    }

    pub(crate) fn import_target(&self, importer: &Path, specifier: &str) -> Option<&ImportTarget> {
        self.import_targets.get(importer)?.get(specifier)
    }

    pub(crate) fn import_target_for_kind(
        &self,
        importer: &Path,
        specifier: &str,
        kind: ImportKind,
    ) -> Option<&ImportTarget> {
        self.import_targets
            .get(importer)?
            .get_for_kind(specifier, kind)
    }

    /// `import.meta.glob` alias patterns or bases in `importer`, with the call's
    /// line, that no tsconfig path names: the unknown imports of a glob whose
    /// alias does not resolve.
    pub(crate) fn unresolved_glob_aliases(&self, importer: &Path) -> &[(String, u32)] {
        self.import_targets
            .get(importer)
            .map_or(&[], |targets| targets.unresolved_glob_aliases.as_slice())
    }

    pub(crate) fn glob_targets(&self, importer: &Path) -> &[GlobImportTarget] {
        self.import_targets
            .get(importer)
            .map_or(&[], |targets| targets.glob_targets.as_slice())
    }

    pub(crate) fn unresolved_globs(
        &self,
        importer: &Path,
    ) -> &[no_mistakes_ts_facts::extract::ComputedGlob] {
        self.import_targets
            .get(importer)
            .map_or(&[], |targets| targets.unresolved_globs.as_slice())
    }

    pub(crate) fn template_prefix_target(
        &self,
        importer: &Path,
        prefix: &str,
    ) -> Option<&TemplatePrefixTarget> {
        self.import_targets
            .get(importer)?
            .template_prefixes
            .get(prefix)
    }

    /// Only a proven external builtin has no file. Keep unknown paths
    /// distinct from known non-matches so callers can retain reachable tests.
    #[doc(hidden)]
    pub fn resolved_path_matches(
        &self,
        importer: &Path,
        specifier: &str,
        asset: &Path,
    ) -> Option<bool> {
        let targets = self.import_targets.get(importer)?;
        let record = targets.record_for_kind(specifier, ImportKind::RequireResolve);
        let target = record
            .map(|r| &r.target)
            .or_else(|| targets.get(specifier))?;
        match target {
            ImportTarget::File(path) if path == asset => Some(true),
            ImportTarget::File(_)
                if specifier.starts_with("./")
                    || specifier.starts_with("../")
                    || record.is_some_and(|r| r.literal_require_export) =>
            {
                Some(false)
            }
            ImportTarget::External
                if specifier.starts_with("node:")
                    || (!specifier.contains('/')
                        && crate::codebase::ts_resolver::is_bare_node_builtin(specifier)) =>
            {
                Some(false)
            }
            _ => None,
        }
    }

    #[doc(hidden)]
    pub fn is_external_node_builtin(&self, importer: &Path, specifier: &str) -> bool {
        // An unmatched bare package may be a runtime-only project alias.
        specifier.starts_with("node:")
            && matches!(
                self.import_target(importer, specifier),
                Some(ImportTarget::External)
            )
    }

    #[doc(hidden)]
    pub fn resolved_import_file(&self, importer: &Path, specifier: &str) -> Option<&Path> {
        match self.import_target(importer, specifier)? {
            ImportTarget::File(file) => Some(file),
            _ => None,
        }
    }

    #[doc(hidden)]
    pub fn resolved_import_file_for_kind(
        &self,
        importer: &Path,
        specifier: &str,
        kind: ImportKind,
    ) -> Option<&Path> {
        match self.import_target_for_kind(importer, specifier, kind)? {
            ImportTarget::File(file) => Some(file),
            _ => None,
        }
    }

    /// The runtime workspace entry a test runner loads for this import when it
    /// differs from the TypeScript projection, and the ordinary target otherwise.
    pub(crate) fn resolved_runtime_import_file_for_kind(
        &self,
        importer: &Path,
        specifier: &str,
        kind: ImportKind,
    ) -> Option<&Path> {
        let record = self
            .import_targets
            .get(importer)?
            .record_for_kind(specifier, kind)?;
        if let Some(entry) = &record.workspace_entry {
            return Some(entry.as_ref());
        }
        match &record.target {
            ImportTarget::File(file) => Some(file),
            _ => None,
        }
    }

    /// True when this import makes an edge of an allowed kind.
    pub(crate) fn follows_import(
        &self,
        importer: &Path,
        specifier: &str,
        kind: ImportKind,
        allowed: Option<&std::collections::HashSet<super::EdgeKind>>,
    ) -> bool {
        self.import_targets
            .get(importer)
            .and_then(|targets| targets.record_for_kind(specifier, kind))
            .is_some_and(|record| {
                super::ORDERED_IMPORT_EDGES.into_iter().any(|edge| {
                    record.graph_edges & super::import_edge_bit(edge) != 0
                        && allowed.is_none_or(|allowed| allowed.contains(&edge))
                })
            })
    }

    #[doc(hidden)]
    pub fn local_import_resolutions(
        &self,
    ) -> impl Iterator<
        Item = (
            &Path,
            impl Iterator<Item = (&str, Option<&Path>, ImportKind)>,
        ),
    > {
        self.import_resolutions(false)
    }

    // Losing the last main can turn a baseUrl import into an external module.
    pub(crate) fn import_resolutions(
        &self,
        include_external: bool,
    ) -> impl Iterator<
        Item = (
            &Path,
            impl Iterator<Item = (&str, Option<&Path>, ImportKind)>,
        ),
    > {
        self.import_targets.iter().map(move |(importer, targets)| {
            let imports = targets
                .records
                .iter()
                .flat_map(move |(specifier, records)| {
                    records.by_kind.iter().filter_map(move |(kind, record)| {
                        let resolved = match &record.target {
                            ImportTarget::File(path) if record.dependency_eligible => {
                                Some(path.as_path())
                            }
                            ImportTarget::Unresolved if record.dependency_eligible => None,
                            ImportTarget::External
                                if include_external && record.dependency_eligible =>
                            {
                                None
                            }
                            ImportTarget::File(_)
                            | ImportTarget::Unresolved
                            | ImportTarget::External
                            | ImportTarget::Ambiguous => return None,
                        };
                        Some((specifier.as_str(), resolved, *kind))
                    })
                });
            (importer.as_path(), imports)
        })
    }
}
