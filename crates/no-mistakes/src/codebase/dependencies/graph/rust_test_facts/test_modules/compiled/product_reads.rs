use super::super::super::modules::Modules;
use super::fixture_path;
use crate::codebase::dependencies::graph::LinkedInputs;
use crate::codebase::ts_resolver::normalize_path;
use no_mistakes_invocation::RepoPath;
use std::path::Path;

impl super::Compiled {
    pub(in super::super) fn record_product_reads<'a, I: Iterator<Item = &'a Path>>(
        &mut self,
        modules: &Modules<'_>,
        root: &Path,
        links: Option<&LinkedInputs>,
        resolve: impl Fn(&Path, &Path, &str) -> I,
    ) {
        for (file, (owner, parsed)) in &modules.inventory {
            if !self.product.contains(*file) {
                continue;
            }
            for raw in &parsed.fixture_refs {
                let spec = raw.strip_prefix("computed:").unwrap_or(raw.as_str());
                let resolved = if let Some(suffix) = spec.strip_prefix("repo:") {
                    let suffix = suffix.trim_end_matches('/');
                    self.product_read_suffixes.insert(suffix.into());
                    Some(normalize_path(&RepoPath::resolve_os_path(root, suffix)))
                } else {
                    fixture_path(file, owner, spec)
                };
                if let Some(resolved) = resolved {
                    for target in links
                        .map(|links| links.project_targets(&resolved))
                        .unwrap_or_default()
                    {
                        self.product_reads.insert(target);
                    }
                    self.product_reads.insert(resolved);
                }
                for target in resolve(file, owner, spec) {
                    self.product_reads.insert(target.to_owned());
                }
            }
        }
    }
}
