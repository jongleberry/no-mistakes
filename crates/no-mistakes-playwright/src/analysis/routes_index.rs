use crate::analysis::context::{RouteIndex, RouteTarget};
use crate::facts::paths::relative_string;
use crate::matcher;
use crate::routes::Route;
use crate::url::is_dynamic_pattern_segment;
use std::path::Path;

pub fn route_index(root: &Path, routes: &[Route]) -> RouteIndex {
    let mut index = RouteIndex::default();
    for route in routes {
        // URL occurrences alone cannot establish a client transition from the
        // intercepting layout. Keep the slot in the coverage inventory.
        let file = relative_string(root, &route.file);
        if crate::routes::intercepted(&file) {
            continue;
        }
        let target = RouteTarget {
            route_file: std::sync::Arc::new(file),
            pattern: std::sync::Arc::new(route.pattern.clone()),
            segments: matcher::pattern_segments(&route.pattern)
                .into_iter()
                .map(str::to_string)
                .collect(),
        };
        match target.segments.first() {
            None => index.root.push(target),
            Some(first) if is_dynamic_pattern_segment(first) => index.dynamic_first.push(target),
            Some(first) => index
                .literal_first
                .entry(first.clone())
                .or_default()
                .push(target),
        }
    }
    index
}

pub fn route_specificity(segments: &[String]) -> Vec<u8> {
    let mut specificity: Vec<u8> = segments
        .iter()
        .map(|segment| {
            if segment == "**" {
                0
            } else if segment == "*" {
                1
            } else if segment.starts_with(':') {
                2
            } else {
                3
            }
        })
        .collect();
    specificity.push(4);
    specificity
}

impl RouteIndex {
    /// A literal Next basePath takes precedence over catch-alls and physical
    /// routes that happen to carry the prefix themselves.
    pub fn navigation_paths(&self, raw: &str, bases: &[String]) -> Vec<String> {
        if let Some(mount) = self.next_mount.as_deref() {
            return crate::url::navigation_paths(raw, bases)
                .into_iter()
                .map(|path| local_path(&path, mount).map(str::to_owned).unwrap_or(path))
                .collect();
        }
        if raw.starts_with('/') {
            return crate::url::navigation_paths(raw, bases);
        }
        let mut paths = Vec::new();
        for base in bases {
            for path in crate::url::navigation_paths(raw, std::slice::from_ref(base)) {
                paths.push(match self.mounted_path(&path, base) {
                    Some(local) => local.to_owned(),
                    None => path,
                });
            }
        }
        paths.sort();
        paths.dedup();
        paths
    }

    fn mounted_path<'a>(&self, path: &'a str, base: &str) -> Option<&'a str> {
        let (_, base_path) = crate::url::split_origin(base)?;
        let mount = base_path.split(['?', '#']).next()?.trim_end_matches('/');
        if mount.is_empty() || self.can_open(path) {
            return None;
        }
        local_path(path, mount).filter(|local| self.can_open(local))
    }

    pub fn candidates<'a>(&'a self, reference_segments: &[&str]) -> Vec<&'a RouteTarget> {
        if reference_segments.is_empty() {
            return self.root.iter().chain(&self.dynamic_first).collect();
        }

        let mut candidates: Vec<&RouteTarget> = self.dynamic_first.iter().collect();
        if let Some(literal) = self.literal_first.get(reference_segments[0]) {
            candidates.extend(literal);
        }
        candidates
    }

    /// Every route whose pattern accepts the path of `url`.
    pub fn matching(&self, url: &str) -> Vec<&RouteTarget> {
        let segments = matcher::reference_segments(url);
        self.candidates(&segments)
            .into_iter()
            .filter(|route| matcher::matches_segments(&segments, &route.segments))
            .collect()
    }

    pub fn can_open(&self, url: &str) -> bool {
        !self.matching(url).is_empty() || !self.unlinked(url).is_empty()
    }

    /// The routes a URL with unknown parts can open but is not linked to. A more
    /// specific linked route takes every URL from a route of the same length.
    pub fn unlinked<'a>(&'a self, url: &str) -> Vec<&'a RouteTarget> {
        let reference = matcher::reference_segments(url);
        let candidates = match reference.first() {
            Some(first) if first.contains("${") => self
                .literal_first
                .values()
                .flatten()
                .chain(&self.root)
                .chain(&self.dynamic_first)
                .collect(),
            _ => self.candidates(&reference),
        };
        let (linked, mut unlinked): (Vec<&RouteTarget>, Vec<_>) = candidates
            .into_iter()
            .filter(|route| matcher::can_match_segments(&reference, &route.segments))
            .partition(|route| matcher::matches_segments(&reference, &route.segments));
        unlinked.retain(|route| {
            !linked.iter().any(|linked| {
                linked.segments.len() == route.segments.len()
                    && route_specificity(&linked.segments) > route_specificity(&route.segments)
            })
        });
        unlinked
    }
}

fn local_path<'a>(path: &'a str, mount: &str) -> Option<&'a str> {
    let suffix = path.strip_prefix(mount)?;
    let local = if suffix.is_empty() { "/" } else { suffix };
    local.starts_with('/').then_some(local)
}
