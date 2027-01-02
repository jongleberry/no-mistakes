use super::{BaselineCoverage, BaselineSite, SqlScopes};
use crate::check_ratchet::BaselineDocument;
use crate::codebase::check_facts::PathMembership;
use crate::fx::FxHashMap;
use no_mistakes_invocation::RepoPath;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
#[cfg(any(test, feature = "test-support"))]
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;

impl BaselineCoverage {
    #[doc(hidden)]
    pub fn seed_owner_existence(&mut self, files: &[PathBuf], baseline: Option<&BaselineDocument>) {
        if let Self::Complete { scopes, .. } = self {
            scopes.owner_missing.seed(&scopes.root, files, baseline);
        }
    }

    #[cfg(any(test, feature = "test-support"))]
    #[doc(hidden)]
    pub fn owner_probe_count(&self) -> usize {
        match self {
            Self::Complete { scopes, .. } => scopes.owner_missing.probe_count(),
            Self::Incomplete => 0,
        }
    }
}

#[derive(Default)]
pub(super) struct OwnerMissingCache {
    missing: Mutex<FxHashMap<String, bool>>,
    #[cfg(any(test, feature = "test-support"))]
    probes: AtomicUsize,
}

impl OwnerMissingCache {
    pub(super) fn seed(&self, root: &Path, files: &[PathBuf], baseline: Option<&BaselineDocument>) {
        let Some(baseline) = baseline else { return };
        let present = PathMembership::new(files);
        let mut cache = self.missing.lock().unwrap_or_else(|e| e.into_inner());
        for profile in baseline.entries.iter().flat_map(|e| &e.analysis_profiles) {
            let Some(owner) = owner_profile_path(profile) else {
                continue;
            };
            if cache.contains_key(owner) {
                continue;
            }
            let missing = resolve_owner_path(root, owner)
                .is_some_and(|path| !present.contains(&path) && self.probe_missing(&path));
            cache.insert(owner.to_owned(), missing);
        }
    }

    pub(super) fn is_missing(&self, root: &Path, file: &str) -> bool {
        let mut cache = self.missing.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(&missing) = cache.get(file) {
            return missing;
        }
        let missing = resolve_owner_path(root, file).is_some_and(|path| self.probe_missing(&path));
        cache.insert(file.to_owned(), missing);
        missing
    }

    fn probe_missing(&self, path: &Path) -> bool {
        #[cfg(any(test, feature = "test-support"))]
        self.probes.fetch_add(1, Ordering::Relaxed);
        std::fs::symlink_metadata(path)
            .is_err_and(|error| error.kind() == std::io::ErrorKind::NotFound)
    }

    #[cfg(any(test, feature = "test-support"))]
    pub(super) fn probe_count(&self) -> usize {
        self.probes.load(Ordering::Relaxed)
    }
}

impl SqlScopes {
    pub(super) fn can_transfer_owner_profile(
        &self,
        site: &BaselineSite,
        entry_profiles: &BTreeSet<String>,
    ) -> bool {
        let Some(prefix) = single_owner_prefix(&site.analysis_profiles) else {
            return false;
        };
        if entry_profiles.is_empty()
            || !entry_profiles
                .iter()
                .all(|profile| profile.starts_with(prefix))
        {
            return false;
        }
        let path = RepoPath::resolve_native_path(&self.root, Path::new(&site.file));
        entry_profiles.iter().all(|profile| {
            self.profile_covers(&site.kind, profile, &path, &site.file)
                && profile
                    .strip_prefix(prefix)
                    .is_some_and(|owner| self.owner_missing.is_missing(&self.root, owner))
        })
    }
}

fn resolve_owner_path(root: &Path, file: &str) -> Option<PathBuf> {
    no_mistakes_rule_kernel::baseline::relative_baseline_path(
        "baselineRatchet",
        "executor file",
        file,
    )
    .ok()
    .map(|relative| RepoPath::resolve_native_path(root, &relative))
}

fn owner_profile_path(profile: &str) -> Option<&str> {
    profile
        .strip_prefix(super::super::SQL_ADVISORY_OWNER_PROFILE)
        .or_else(|| profile.strip_prefix(super::super::REQUIRED_PREDICATE_OWNER_PROFILE))
}

fn single_owner_prefix(profiles: &BTreeSet<String>) -> Option<&'static str> {
    if profiles.len() != 1 {
        return None;
    }
    let profile = profiles.iter().next()?;
    [
        super::super::SQL_ADVISORY_OWNER_PROFILE,
        super::super::REQUIRED_PREDICATE_OWNER_PROFILE,
    ]
    .into_iter()
    .find(|prefix| profile.starts_with(prefix))
}
