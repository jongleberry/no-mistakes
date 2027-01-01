use super::{git, Edge, Lock, Registry};
use no_mistakes_lockfile::lockfile::CargoRecord;
use url::Url;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum SourceMatch {
    Direct,
    Patch,
    None,
}

impl Lock {
    pub(super) fn source_match(
        &self,
        edge: &Edge,
        record: &CargoRecord,
        registry: Option<Registry<'_>>,
    ) -> SourceMatch {
        let Some(source) = record.source.as_deref() else {
            return SourceMatch::None;
        };
        if registry.is_some_and(|registry| registry.matches_lock(source)) {
            return SourceMatch::Direct;
        }
        let url = source
            .strip_prefix("git+")
            .and_then(|source| Url::parse(source).ok());
        // A mixed lock can preserve the explicit master selector for this
        // repository. Only the collapsed representation needs legacy matching.
        let legacy_master = url.as_ref().is_some_and(|url| {
            self.unversioned
                && url.query().is_none()
                && !self.explicit_master.contains(&git::canonical(url.clone()))
        });
        if url
            .as_ref()
            .is_some_and(|url| edge.source.matches(url, legacy_master))
        {
            return SourceMatch::Direct;
        }
        let patched = self.patches.iter().any(|(upstream, specs)| {
            let upstream_matches = if let Some(registry) = registry {
                registry.matches_patch(upstream)
            } else {
                edge.source
                    .git
                    .as_deref()
                    .is_some_and(|git| git::same_repository(upstream, git))
            };
            upstream_matches
                && specs.iter().any(|(alias, spec)| {
                    spec.patches(
                        alias,
                        &edge.name,
                        &record.version,
                        source,
                        legacy_master,
                        &self.registries,
                    )
                })
        });
        if patched {
            SourceMatch::Patch
        } else {
            SourceMatch::None
        }
    }
}
