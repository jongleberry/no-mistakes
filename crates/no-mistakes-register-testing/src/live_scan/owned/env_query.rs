use super::{env, path_provenance, Owners};
use no_mistakes_core::codebase::dependencies::graph::{ResolvedCallSite, TsFactLookup};
use no_mistakes_core::codebase::rules::call_policy::site_source_node;

impl Owners<'_> {
    pub(super) fn overlapping_env(
        &self,
        file: &std::path::Path,
        offset: u32,
        name: &str,
        facts: &dyn TsFactLookup,
    ) -> bool {
        let overlap = self.setups.concurrent(file)
            || facts
                .get_ts_facts(file)
                .and_then(path_provenance)
                .is_some_and(|paths| {
                    paths
                        .lifecycle_overlaps
                        .iter()
                        .any(|(start, end)| *start <= offset && offset < *end)
                });
        overlap
            && (self
                .imported
                .has_cleanup(file, name, facts, &self.consumed, &self.fixture_dirs)
                || self.setups.has_cleanup(
                    file,
                    name,
                    facts,
                    &self.imported,
                    &self.consumed,
                    &self.fixture_dirs,
                ))
    }

    pub(super) fn env_owned(
        &self,
        name: &str,
        capture: Option<u32>,
        site: &ResolvedCallSite,
        facts: &dyn TsFactLookup,
    ) -> bool {
        if let Some(offset) = capture {
            return self.captured_env_owned(name, offset, site, facts);
        }
        if !self.env.all_owned(name) {
            return self.local_env_owned(name, site, facts);
        }
        let Some(entries) = self.entries(site_source_node(site)) else {
            return false;
        };
        !entries.is_empty()
            && entries.iter().all(|entry| {
                if self.overlapping_env(&entry.file, entry.offset, name, facts) {
                    return false;
                }
                facts
                    .get_ts_facts(&entry.file)
                    .and_then(path_provenance)
                    .is_some_and(|provenance| {
                        if env::cleanup_read(provenance, name, entry.offset) {
                            return false;
                        }
                        env::dominated(provenance, name, entry.offset, &self.fixture_dirs)
                            || self.imported.owns(
                                &entry.file,
                                name,
                                facts,
                                &self.environment_consumed,
                                &self.fixture_dirs,
                            )
                            || self.setups.owns(
                                &entry.file,
                                name,
                                facts,
                                &self.imported,
                                &self.environment_consumed,
                                &self.fixture_dirs,
                            )
                    })
            })
    }
}

impl Owners<'_> {
    pub(super) fn env_path_owned(
        &self,
        path: &no_mistakes_core::codebase::ts_source::module_facts::arguments::PathOrigin,
        site: &ResolvedCallSite,
        facts: &dyn TsFactLookup,
    ) -> bool {
        let Some((name, capture)) = path.environment() else {
            return false;
        };
        if path.glob_cwd_len.is_none()
            && super::super::enumerators::is_glob(site)
            && self.env.late_fixture(name, site).is_some()
        {
            return false;
        }
        let Some(entry) = path.captured_env.as_ref().and_then(|capture| capture.entry) else {
            return self.env_owned(name, capture, site, facts);
        };
        let source = site_source_node(site);
        !path.inexact_components
            && site.caller_id.is_some_and(|id| id.0 == entry)
            && self.env.all_owned(name)
            && self.proven_target(&source)
            && !self.closure_unknown(&site.file)
            && self.caller_blocked(&source, facts).is_none()
            && self.env_owned(name, None, site, facts)
    }

    pub(super) fn captured_env_owned(
        &self,
        name: &str,
        offset: u32,
        site: &ResolvedCallSite,
        facts: &dyn TsFactLookup,
    ) -> bool {
        if !self.env.all_owned(name) || self.closure_unknown(&site.file) {
            return false;
        }
        let Some(paths) = facts.get_ts_facts(&site.file).and_then(path_provenance) else {
            return false;
        };
        if env::dominated(paths, name, offset, &self.fixture_dirs)
            || self.imported.owns(
                &site.file,
                name,
                facts,
                &self.environment_consumed,
                &self.fixture_dirs,
            )
        {
            return true;
        }
        let Some(entries) = self.entries(site_source_node(site)) else {
            return false;
        };
        !entries.is_empty()
            && entries.iter().all(|entry| {
                self.setups.owns_at(
                    super::setups::ReadSite::Capture {
                        test: &entry.file,
                        module: &site.file,
                    },
                    name,
                    facts,
                    &self.imported,
                    &self.environment_consumed,
                    &self.fixture_dirs,
                )
            })
    }
}
