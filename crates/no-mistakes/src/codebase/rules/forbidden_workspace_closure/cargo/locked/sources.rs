use super::{git, Edge, Lock, Registry};
use no_mistakes_lockfile::lockfile::CargoRecord;
use url::Url;

impl Lock {
    pub(super) fn matches_source(
        &self,
        edge: &Edge,
        record: &CargoRecord,
        registry: Option<Registry<'_>>,
    ) -> bool {
        let Some(source) = record.source.as_deref() else {
            return false;
        };
        if registry.is_some_and(|registry| registry.matches_lock(source)) {
            return true;
        }
        let Some(url) = source.strip_prefix("git+").and_then(|source| Url::parse(source).ok()) else {
            return false;
        };
        // A mixed lock can preserve the explicit master selector for this
        // repository. Only the collapsed representation needs legacy matching.
        let legacy_master = self.unversioned && url.query().is_none()
            && !self.explicit_master.contains(&git::canonical(url.clone()));
        edge.source.matches(&url, legacy_master)
            || self.patches.iter().any(|(upstream, specs)| {
                let upstream_matches = if let Some(registry) = registry {
                    registry.matches_patch(upstream)
                } else {
                    edge.source.git.as_deref()
                        .is_some_and(|git| git::same_repository(upstream, git))
                };
                upstream_matches && specs.iter().any(|(alias, spec)| {
                    spec.patches(alias, &edge.name, &url, legacy_master)
                })
            })
    }
}
