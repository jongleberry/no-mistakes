use super::Route;
use crate::config::v2::schema::RewriteRule;
use std::path::PathBuf;

pub fn normalize_nextjs_pattern(pattern: &str) -> String {
    let without_query = pattern.split('?').next().unwrap_or(pattern);
    let without_fragment = without_query.split('#').next().unwrap_or(without_query);
    let raw = without_fragment
        .strip_prefix('/')
        .unwrap_or(without_fragment)
        .trim_end_matches('/');
    if raw.is_empty() {
        return "/".to_string();
    }
    let segments: Vec<&str> = raw.split('/').filter(|s| !s.is_empty()).collect();
    let last = segments.len().saturating_sub(1);
    let normalized: Vec<String> = segments
        .iter()
        .enumerate()
        .map(|(i, seg)| {
            if let Some(stripped) = seg.strip_prefix(':') {
                if stripped.ends_with('*') && i == last {
                    "**".to_string()
                } else if stripped.ends_with('+') && i == last {
                    "*".to_string()
                } else {
                    seg.to_string()
                }
            } else {
                seg.to_string()
            }
        })
        .collect();
    format!("/{}", normalized.join("/"))
}

pub fn destination_contained_by_route(dest: &[&str], route: &[&str]) -> bool {
    let has_optional = route.iter().any(|segment| is_optional(segment));
    let mut failed = rustc_hash::FxHashSet::default();
    contained_from(dest, route, has_optional, &mut failed)
}

fn contained_from(
    dest: &[&str],
    route: &[&str],
    has_optional: bool,
    failed: &mut rustc_hash::FxHashSet<(usize, usize)>,
) -> bool {
    let state = (dest.len(), route.len());
    if failed.contains(&state) {
        return false;
    }
    let matched = match (dest, route) {
        ([], []) => true,
        (_, [r]) if is_zero_or_more(r) => true,
        (dest, [r]) if is_one_or_more(r) => !dest.is_empty() && dest != ["**"],
        (["*"], [r]) if has_optional && r.starts_with(':') => true,
        (_, []) => false,
        (dest, [r, route_rest @ ..]) if is_optional(r) => {
            contained_from(dest, route_rest, has_optional, failed)
                || dest.split_first().is_some_and(|(&d, dest_rest)| {
                    segment_contained(d, r)
                        && contained_from(dest_rest, route_rest, has_optional, failed)
                })
        }
        ([], _) => false,
        ([d, dest_rest @ ..], [r, route_rest @ ..]) => {
            segment_contained(d, r) && contained_from(dest_rest, route_rest, has_optional, failed)
        }
    };
    if !matched {
        failed.insert(state);
    }
    matched
}

fn is_zero_or_more(segment: &str) -> bool {
    segment == "**" || (segment.starts_with(':') && segment.ends_with('*'))
}

fn is_one_or_more(segment: &str) -> bool {
    segment == "*" || (segment.starts_with(':') && segment.ends_with('+'))
}

fn is_optional(segment: &str) -> bool {
    segment.starts_with(':') && segment.ends_with('?')
}

fn segment_contained(dest: &str, route: &str) -> bool {
    if dest == "**" || dest == "*" {
        return false;
    }
    route.starts_with(':') || route == "*" || route == "**" || dest == route
}

pub fn expand_rewrites(rewrites: &[RewriteRule], real_routes: &[Route]) -> Vec<Route> {
    let mut virtual_routes = Vec::new();
    let route_segments: Vec<Vec<String>> = real_routes
        .iter()
        .map(|r| {
            segments(&r.pattern)
                .into_iter()
                .map(str::to_string)
                .collect()
        })
        .collect();

    for rewrite in rewrites {
        let norm_source = normalize_nextjs_pattern(&rewrite.source);
        let norm_dest = normalize_nextjs_pattern(&rewrite.destination);
        if norm_source == norm_dest {
            continue;
        }
        let dest_segs = segments(&norm_dest);
        for (i, real) in real_routes.iter().enumerate() {
            let route_segs: Vec<&str> = route_segments[i].iter().map(String::as_str).collect();
            if destination_contained_by_route(&dest_segs, &route_segs) {
                virtual_routes.push(Route {
                    file: real.file.clone(),
                    pattern: norm_source.clone(),
                });
            }
        }
    }

    virtual_routes.sort_by(|a, b| a.pattern.cmp(&b.pattern).then_with(|| a.file.cmp(&b.file)));
    virtual_routes.dedup_by(|a, b| a.pattern == b.pattern && a.file == b.file);
    virtual_routes
}

pub fn expand_rewrites_as_tuples(
    rewrites: &[RewriteRule],
    real_routes: &[(PathBuf, String)],
) -> Vec<(PathBuf, String)> {
    let routes: Vec<Route> = real_routes
        .iter()
        .map(|(file, pattern)| Route {
            file: file.clone(),
            pattern: pattern.clone(),
        })
        .collect();
    expand_rewrites(rewrites, &routes)
        .into_iter()
        .map(|r| (r.file, r.pattern))
        .collect()
}

pub(crate) fn expand_rewrites_with_sources(
    rewrites: &[RewriteRule],
    real_routes: &[(PathBuf, String)],
) -> Vec<(PathBuf, String, String)> {
    let route_segments: Vec<Vec<String>> = real_routes
        .iter()
        .map(|(_, pattern)| segments(pattern).into_iter().map(str::to_string).collect())
        .collect();
    let mut out = Vec::new();
    for rewrite in rewrites {
        let norm_source = normalize_nextjs_pattern(&rewrite.source);
        let norm_dest = normalize_nextjs_pattern(&rewrite.destination);
        if norm_source == norm_dest {
            continue;
        }
        let dest_segs = segments(&norm_dest);
        for (i, (file, pattern)) in real_routes.iter().enumerate() {
            let route_segs: Vec<&str> = route_segments[i].iter().map(String::as_str).collect();
            if destination_contained_by_route(&dest_segs, &route_segs) {
                out.push((file.clone(), norm_source.clone(), pattern.clone()));
            }
        }
    }
    out.sort();
    out.dedup();
    out
}

pub(crate) use no_mistakes_playwright::matcher::segments;

#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
mod integration_tests;
#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod tests;
