use super::super::super::modules::Modules;
use super::{fixture_path, Compiled};
use crate::codebase::dependencies::graph::LinkedInputs;
use crate::codebase::ts_resolver::normalize_path;
use no_mistakes_invocation::RepoPath;
use std::path::Path;

impl Compiled {
    pub(in super::super) fn record_product_reads(
        &mut self,
        modules: &Modules<'_>,
        root: &Path,
        links: Option<&LinkedInputs>,
    ) {
        for (file, (owner, parsed)) in &modules.inventory {
            if !self.product.contains(*file) {
                continue;
            }
            for raw in &parsed.fixture_refs {
                let spec = raw.strip_prefix("computed:").unwrap_or(raw);
                let target = if let Some(suffix) = spec.strip_prefix("repo:") {
                    Some(normalize_path(&RepoPath::resolve_os_path(root, suffix)))
                } else {
                    let owner = if spec.starts_with("manifest:") {
                        *owner
                    } else {
                        *file
                    };
                    fixture_path(file, owner, spec)
                };
                let Some(target) = target else { continue };
                for target in links
                    .map(|links| links.project_targets(&target))
                    .unwrap_or_default()
                    .into_iter()
                    .chain(std::iter::once(target))
                {
                    self.product_reads.insert(target);
                }
            }
        }
    }
}
