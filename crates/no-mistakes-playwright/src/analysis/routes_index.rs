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

    /// Every route that accepts the destination after redirects and rewrites.
    /// Returns no routes when the URL maps to a non-page destination.
    pub fn matching(&self, url: &str) -> Vec<&RouteTarget> {
        self.visit_matches(url, &mut false)
    }

    pub(super) fn visit_matches(&self, url: &str, uncertain: &mut bool) -> Vec<&RouteTarget> {
        let (target, _, unresolved) = self.resolve_visit(url);
        *uncertain |= unresolved;
        let Some(url) = target else {
            return Vec::new();
        };
        self.filesystem_matches(&url)
    }

    fn filesystem_matches(&self, url: &str) -> Vec<&RouteTarget> {
        let segments = matcher::reference_segments(url);
        self.candidates(&segments)
            .into_iter()
            .filter(|route| matcher::matches_segments(&segments, &route.segments))
            .collect()
    }

    pub fn best_filesystem_matches(&self, url: &str) -> Vec<&RouteTarget> {
        let segments = matcher::reference_segments(url);
        let matches: Vec<_> = self
            .candidates(&segments)
            .into_iter()
            .filter_map(|route| {
                matcher::match_specificity(&segments, &route.segments).map(|spec| (route, spec))
            })
            .collect();
        let Some(best) = matches.iter().map(|(_, spec)| spec).max() else {
            return Vec::new();
        };
        matches
            .iter()
            .filter(|(_, spec)| spec == best)
            .map(|(route, _)| *route)
            .collect()
    }

    pub fn best_visit_matches(&self, url: &str, uncertain: &mut bool) -> Vec<&RouteTarget> {
        let (target, _, unresolved) = self.resolve_visit(url);
        *uncertain |= unresolved;
        let Some(url) = target else {
            return Vec::new();
        };
        if !self.sveltekit_base_unreadable {
            return self.best_filesystem_matches(&url);
        }
        *uncertain = true;
        let mut matched = self.best_filesystem_matches(&url);
        let path = matcher::reference_path(&url);
        let suffixes = path
            .char_indices()
            .filter(|&(i, c)| c == '/' && i > 0)
            .map(|(i, _)| &path[i..])
            .chain((path != "/").then_some("/"));
        for suffix in suffixes {
            for route in self.best_filesystem_matches(suffix) {
                if !matched
                    .iter()
                    .any(|existing| std::ptr::eq(*existing, route))
                {
                    matched.push(route);
                }
            }
        }
        matched
    }

    pub fn best_filesystem_match(&self, url: &str) -> Option<matcher::MatchSpecificity> {
        let segments = matcher::reference_segments(url);
        self.candidates(&segments)
            .into_iter()
            .filter_map(|route| matcher::match_specificity(&segments, &route.segments))
            .max()
    }

    pub fn can_open(&self, url: &str) -> bool {
        !self.matching(url).is_empty() || !self.unlinked(url).is_empty()
    }

    /// The routes a URL with unknown parts can open but is not linked to. A more
    /// specific linked route takes every URL from a route of the same length.
    pub fn unlinked<'a>(&'a self, browser: &str) -> Vec<&'a RouteTarget> {
        let Some(url) = self.mapped_url(browser) else {
            let mut possible = self.possible_alias_pages(browser);
            if browser.contains("${") {
                possible.extend(self.possible_mounted_pages(browser));
            }
            return possible;
        };
        let reference = matcher::reference_segments(&url);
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
        for route in self.possible_alias_pages(browser) {
            if !linked
                .iter()
                .chain(&unlinked)
                .any(|r| std::ptr::eq(*r, route))
            {
                unlinked.push(route);
            }
        }
        unlinked
    }
}

mod partial;

mod visits;
