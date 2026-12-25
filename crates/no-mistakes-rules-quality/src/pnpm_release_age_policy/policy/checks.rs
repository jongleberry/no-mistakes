use super::package_glob::PackageGlob;
use super::registry::{invalid_glob, Registry};
use super::{push, ExcludeEntry, FileKind, Issue, Options};
use std::collections::{HashMap, HashSet};

#[derive(Default)]
pub(super) struct Exemptions<'a> {
    pub(super) exact: HashSet<&'a str>,
    pub(super) globs: Vec<PackageGlob>,
}

impl<'a> Exemptions<'a> {
    pub(super) fn insert(
        &mut self,
        issues: &mut Vec<Issue>,
        file: FileKind,
        value: &'a str,
        registry: &Registry,
        location: Option<&str>,
    ) {
        if PackageGlob::is_glob(value) {
            if let Some(glob) = PackageGlob::new(value) {
                registry.check_glob(issues, file, value, &glob, location);
                self.globs.push(glob);
            } else {
                invalid_glob(issues, file, value, location);
            }
        } else {
            self.exact.insert(value);
            if matches!(file, FileKind::Workspace)
                && !registry.permanent.contains_key(value)
                && !registry.temporary.contains_key(value)
            {
                push(
                    issues,
                    file,
                    value,
                    "is not in a release-age exemption registry",
                );
            }
        }
    }

    pub(super) fn covers(&self, name: &str) -> bool {
        self.exact.contains(name) || self.globs.iter().any(|glob| glob.matches(name))
    }

    pub(super) fn is_empty(&self) -> bool {
        self.exact.is_empty() && self.globs.is_empty()
    }
}

pub(super) fn exclude(
    issues: &mut Vec<Issue>,
    entries: &[ExcludeEntry],
    registry: &Registry,
    exclude_key: &str,
) {
    if entries
        .iter()
        .any(|entry| matches!(entry, ExcludeEntry::Conflict))
    {
        return;
    }
    let mut seen = HashSet::new();
    let mut exemptions = Exemptions::default();
    for entry in entries {
        let ExcludeEntry::Name(name) = entry else {
            continue;
        };
        if !seen.insert(name) {
            push(issues, FileKind::Workspace, name, "duplicates");
        }
        exemptions.insert(issues, FileKind::Workspace, name, registry, None);
    }
    for name in registry
        .permanent
        .keys()
        .copied()
        .filter(|name| !exemptions.covers(name))
        .chain(
            registry
                .temporary
                .keys()
                .map(String::as_str)
                .filter(|selector| !exemptions.exact.contains(selector)),
        )
    {
        push(
            issues,
            FileKind::Workspace,
            name,
            &format!("is missing from {exclude_key}"),
        );
    }
}

pub(super) fn graph(
    issues: &mut Vec<Issue>,
    opts: &Options,
    active_names: &HashSet<&str>,
    permanent: &HashMap<&str, usize>,
    never_downloaded: &HashSet<String>,
    complete: bool,
) {
    if !opts.scoped_prefixes.is_empty() {
        for name in active_names {
            if opts
                .scoped_prefixes
                .iter()
                .any(|prefix| name.starts_with(prefix))
                && !permanent.contains_key(name)
                && !never_downloaded.contains(*name)
            {
                push(
                    issues,
                    FileKind::Lockfile,
                    name,
                    "is an active first-party package missing from permanentPackages",
                );
            }
        }
    }
    for (name, index) in permanent {
        if complete && !active_names.contains(name) {
            push(
                issues,
                FileKind::Config("permanentPackages", (*index).into()),
                name,
                "is registered but absent from package manifests and the lockfile; remove the entry",
            );
        }
    }
}

pub(super) fn temporary_lockfile(
    issues: &mut Vec<Issue>,
    keys: &[String],
    temporary: &HashMap<String, FileKind>,
    matches_selector: fn(&str, &str) -> bool,
) {
    for (selector, at) in temporary {
        if !keys.iter().any(|key| matches_selector(key, selector)) {
            push(
                issues,
                *at,
                selector,
                "is absent from lockfile packages; remove the entry",
            );
        }
    }
}
