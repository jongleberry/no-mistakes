use super::package_glob::PackageGlob;
use super::{push, validation, FileKind, Issue, Options};
use std::collections::{HashMap, HashSet};

pub(super) struct Registry<'a> {
    /// Each permanent package name, with the index of its `permanentPackages` entry.
    pub(super) permanent: HashMap<&'a str, usize>,
    /// Each temporary selector, with its option and entry index.
    pub(super) temporary: HashMap<String, FileKind>,
    lock_names: HashSet<&'a str>,
    complete: bool,
}

impl<'a> Registry<'a> {
    pub(super) fn new(
        opts: &'a Options,
        active_names: &HashSet<&'a str>,
        lock_names: HashSet<&'a str>,
        complete: bool,
        issues: &mut Vec<Issue>,
    ) -> Self {
        let mut permanent = HashMap::new();
        let mut has_patterns = false;
        for (index, entry) in opts.permanent_packages.iter().enumerate() {
            let at = FileKind::Config("permanentPackages", index.into());
            let Some(pattern) = entry.pattern.as_deref() else {
                if !entry.name.trim().is_empty() {
                    permanent.entry(entry.name.as_str()).or_insert(index);
                }
                continue;
            };
            if !entry.name.trim().is_empty() {
                push(
                    issues,
                    at,
                    pattern,
                    "must use either name or pattern in permanentPackages",
                );
                continue;
            }
            let Some(glob) = PackageGlob::new(pattern) else {
                invalid_glob(issues, at, pattern, None);
                continue;
            };
            has_patterns = true;
            let mut matches = active_names
                .iter()
                .copied()
                .filter(|name| glob.matches(name))
                .peekable();
            if complete && matches.peek().is_none() {
                push(
                    issues,
                    at,
                    pattern,
                    "is registered but matches no package in manifests or the lockfile; remove the entry",
                );
            }
            for name in matches {
                permanent.entry(name).or_insert(index);
            }
        }
        Self {
            permanent,
            temporary: validation::temporary_selectors(opts, issues),
            lock_names,
            complete: complete || !has_patterns,
        }
    }

    pub(super) fn check_glob(
        &self,
        issues: &mut Vec<Issue>,
        file: FileKind,
        value: &str,
        glob: &PackageGlob,
        location: Option<&str>,
    ) {
        let at = location
            .map(|location| format!("in {location} "))
            .unwrap_or_default();
        if let Some(name) = self
            .lock_names
            .iter()
            .filter(|name| !self.permanent.contains_key(*name) && glob.matches(name))
            .min()
        {
            push(
                issues,
                file,
                value,
                &format!(r#"{at}matches lockfile package "{name}" outside permanentPackages"#),
            );
        } else if self.complete && !self.permanent.keys().any(|name| glob.matches(name)) {
            push(
                issues,
                file,
                value,
                &format!("{at}matches no package in permanentPackages"),
            );
        }
    }
}

pub(super) fn invalid_glob(
    issues: &mut Vec<Issue>,
    file: FileKind,
    value: &str,
    location: Option<&str>,
) {
    let at = location
        .map(|location| format!("in {location} "))
        .unwrap_or_default();
    push(
        issues,
        file,
        value,
        &format!("{at}must be a non-empty package-name pattern without a version"),
    );
}
