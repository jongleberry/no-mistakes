use super::context::{AppMount, RouteIndex, RouteTarget};
use super::routes_index::route_specificity;
use crate::url::{navigation_paths, normalize_url, split_origin};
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
            visits.paths.extend(normalize_url(raw, bases));
        }
        for base in bases {
            let one = std::slice::from_ref(base);
            let directory = split_origin(base)
                .map(|(_, path)| {
                    path.split(['?', '#'])
                        .next()
                        .unwrap_or_default()
                        .trim_end_matches('/')
                })
                .unwrap_or_default();
            if directory.is_empty() {
                visits.paths.extend(normalize_url(raw, one));
                continue;
            }
            for path in navigation_paths(raw, one) {
                match &self.next_mount {
                    AppMount::Absent => visits.paths.push(path),
                    AppMount::Known(mount) => visits
                        .paths
                        .extend(local_path(&path, mount).map(str::to_owned)),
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
        let mut possible = original.clone();
        let mut changed = false;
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
        let root = (!destination.is_empty() && local_path(directory, destination).is_some())
            .then_some(destination);
        for mount in prefixes.chain(root) {
            if let Some(local) = local_path(path, mount) {
                let mounted = self.best_pages(local);
                changed |= mounted != original;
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
