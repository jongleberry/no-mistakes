impl Sinks<'_> {
    pub(crate) fn match_proven_site(&self, site: &ResolvedCallSite) -> Option<bool> {
        if !site.alternatives().is_empty() {
            return site
                .alternatives()
                .iter()
                .try_fold(false, |transaction, alternative| {
                    self.match_proven_site(alternative)
                        .map(|matched| transaction || matched)
                });
        }
        let provenance = self.provenance.match_site(site).map(|_| true);
        let returned = site.returned_from().iter().any(|(module, export)| {
            self.returned
                .get(module.as_ref())
                .is_some_and(|exports| exports.contains(export.as_ref()))
        });
        let multiple = site.targets().len() > 1;
        if !multiple && (provenance.is_some() || returned) {
            return Some(true);
        }
        let resolved = site
            .targets()
            .filter_map(|candidate| match candidate.target {
                KnownCallTargetRef::RepositoryFunction { .. } => candidate
                    .node
                    .is_some_and(|node| self.nodes.contains(node))
                    .then_some(false),
                KnownCallTargetRef::ModuleExport {
                    specifier,
                    export_path,
                    ..
                } => self
                    .targets
                    .get(specifier)
                    .is_some_and(|exports| exports.contains(export_path))
                    .then_some(false),
                _ => None,
            })
            .reduce(|left, right| left && right);
        if !multiple {
            return resolved;
        }
        provenance
            .into_iter()
            .chain(returned.then_some(true))
            .chain(resolved)
            .reduce(|left, right| left && right)
    }
}
