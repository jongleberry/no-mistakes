use super::context::{AppMount, RouteIndex, RouteTarget};
use super::routes_index::route_specificity;
use crate::url::{navigation_paths, split_origin};
use std::collections::BTreeSet;

#[derive(Default)]
pub struct Visits {
    pub paths: Vec<String>,
    pub uncertain: BTreeSet<String>,
}

impl RouteIndex {
    pub fn navigation_paths(&self, raw: &str, bases: &[String]) -> Vec<String> {
        self.visits(raw, bases).paths
    }

    /// Only a project with a base directory needs mount resolution. Other
    /// projects keep their original root and same-origin URL matching.
    pub fn visits(&self, raw: &str, bases: &[String]) -> Visits {
        let mut visits = Visits::default();
        if bases.is_empty() {
            visits.paths.extend(self.normalize_visit(raw, bases));
        }
        for base in bases {
            let one = std::slice::from_ref(base);
            let Some(directory) = Self::base_directory(base) else {
                visits.paths.extend(self.normalize_visit(raw, one));
                continue;
            };
            for path in navigation_paths(raw, one) {
                // The mapping index matches browser paths and removes its
                // mount after resolving aliases. Never strip it twice.
                if !self.aliases.mount.is_empty() {
                    visits.paths.push(path);
                    continue;
                }
                match &self.next_mount {
                    AppMount::Absent => visits.paths.push(path),
                    AppMount::Known(mount) => visits
                        .paths
                        .extend(local_path(&path, mount).map(str::to_owned)),
                    // A relative URL can escape the mount even when it lands
                    // at the origin root. Keep explicit root visits unchanged.
                    AppMount::Unresolved { .. }
                        if path == "/" && !crate::url::relative_goto(raw) =>
                    {
                        visits.paths.push(path);
                    }
                    AppMount::Unresolved { .. } => {
                        self.compare_mounts(&path, directory, &mut visits);
                    }
                }
            }
        }
        visits.paths.sort();
        visits.paths.dedup();
        visits
    }

    pub fn base_directory(base: &str) -> Option<&str> {
        let (_, path) = split_origin(base)?;
        let directory = path.split(['?', '#']).next()?.trim_end_matches('/');
        (!directory.is_empty()).then_some(directory)
    }

    pub fn diagnostic_path<'a>(&self, path: &'a str) -> Option<&'a str> {
        if !self.aliases.mount.is_empty() {
            return Some(path);
        }
        match &self.next_mount {
            AppMount::Known(mount) => local_path(path, mount),
            _ => Some(path),
        }
    }

    fn partial_pages(&self, path: &str) -> BTreeSet<String> {
        if !path.contains("${") {
            return BTreeSet::new();
        }
        self.unlinked(path)
            .into_iter()
            .map(|route| route.route_file.to_string())
            .collect()
    }

    fn best_pages(&self, path: &str) -> BTreeSet<String> {
        let matches = self.matching(path);
        let specificity = |route: &RouteTarget| route_specificity(&route.segments);
        let best = matches.iter().map(|route| specificity(route)).max();
        matches
            .into_iter()
            .filter(|route| best.as_ref() == Some(&specificity(route)))
            .map(|route| route.route_file.to_string())
            .collect()
    }

    fn compare_mounts(&self, path: &str, directory: &str, visits: &mut Visits) {
        let original = self.best_pages(path);
        let partial = self.partial_pages(path);
        let mut possible = original.clone();
        possible.extend(partial.iter().cloned());
        // An escaped URL may be outside the deployed app altogether.
        let mut changed = local_path(path, directory).is_none() && !possible.is_empty();
        // A relative visit can escape the base directory. Every proper
        // destination prefix could be the mount, including a sibling.
        let destination = path
            .split(['?', '#'])
            .next()
            .unwrap_or_default()
            .trim_end_matches('/');
        let prefixes = destination
            .match_indices('/')
            .skip(1)
            .map(|(i, _)| &destination[..i]);
        // An escaped destination can itself be a mount for the app root.
        let root = (!destination.is_empty()
            && (local_path(directory, destination).is_some() || self.can_open("/")))
        .then_some(destination);
        for mount in prefixes.chain(root) {
            if let Some(local) = local_path(path, mount) {
                let mounted = self.best_pages(local);
                let unlinked = self.partial_pages(local);
                changed |= mounted != original || unlinked != partial;
                possible.extend(unlinked);
                possible.extend(mounted);
            }
        }
        if changed {
            visits.uncertain.extend(possible);
        } else {
            visits.paths.push(path.to_owned());
        }
    }
}

fn local_path<'a>(path: &'a str, mount: &str) -> Option<&'a str> {
    let suffix = path.split(['?', '#']).next()?.strip_prefix(mount)?;
    let local = if suffix.is_empty() { "/" } else { suffix };
    local.starts_with('/').then_some(local)
}
