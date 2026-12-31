use crate::codebase::ts_routes::refs::{PlaywrightRequestTarget, RouteRef};
use crate::fetch::types::{SkippedHttpHelperCall, SkippedHttpHelperReason};
use crate::playwright::analysis::context::TestProjectDiscovery;
use std::path::Path;

pub(super) enum TargetResolution {
    Refs(Vec<String>),
    Warn,
    Silent,
}

pub(super) fn applicable_projects<'a>(
    root: &Path,
    path: &Path,
    projects: &'a [TestProjectDiscovery],
) -> Vec<&'a TestProjectDiscovery> {
    let norm_path = crate::codebase::ts_resolver::normalize_path(path);
    let rel_root = crate::playwright::fsutil::relative_string(root, &norm_path);
    let abs = crate::playwright::fsutil::slash_path(&norm_path);
    let normalized: Vec<_> = projects
        .iter()
        .map(|p| (p, crate::codebase::ts_resolver::normalize_path(&p.test_dir)))
        .collect();
    let matched: Vec<_> = normalized
        .iter()
        .filter(|(p, dir)| {
            norm_path.starts_with(dir)
                && p.selected(&rel_root, &crate::playwright::fsutil::relative_string(dir, &norm_path), &abs)
                    .is_some()
        })
        .map(|(p, _)| *p)
        .collect();
    if !matched.is_empty() {
        return matched;
    }
    let under_dir: Vec<_> = normalized.iter().filter(|(_, dir)| norm_path.starts_with(dir)).map(|(p, _)| *p).collect();
    if !under_dir.is_empty() {
        return under_dir;
    }
    projects.iter().collect()
}

pub(super) fn base_urls_for<'a>(projects: &[&'a TestProjectDiscovery]) -> (Vec<&'a str>, bool) {
    let mut urls: Vec<&'a str> = projects
        .iter()
        .filter_map(|project| project.context.base_url.as_deref())
        .collect();
    urls.sort_unstable();
    urls.dedup();
    let any_missing = projects.is_empty()
        || projects
            .iter()
            .any(|project| project.context.base_url.is_none());
    (urls, any_missing)
}

pub(super) fn resolve_target(
    target: &PlaywrightRequestTarget,
    base_urls: &[&str],
    any_missing_base: bool,
) -> TargetResolution {
    match target {
        PlaywrightRequestTarget::RootRelative(pattern) => {
            if crate::codebase::ts_routes::refs::should_skip(pattern) {
                TargetResolution::Warn
            } else {
                TargetResolution::Refs(vec![pattern.clone()])
            }
        }
        PlaywrightRequestTarget::BaseUrlPrefixed(tail) => {
            let mut patterns: Vec<String> = base_urls
                .iter()
                .map(|base| join_base_url_prefixed(base, tail))
                .collect();
            if any_missing_base {
                patterns.push(tail.clone());
            }
            dedup_preserve(&mut patterns);
            TargetResolution::Refs(patterns)
        }
        PlaywrightRequestTarget::Relative(raw) => {
            let mut patterns: Vec<String> = base_urls
                .iter()
                .filter_map(|base| resolve_relative_url(base, raw))
                .collect();
            dedup_preserve(&mut patterns);
            if patterns.is_empty() {
                TargetResolution::Warn
            } else {
                TargetResolution::Refs(patterns)
            }
        }
        PlaywrightRequestTarget::AbsoluteUrl(raw) => {
            if !is_valid_absolute_url(raw) {
                return TargetResolution::Warn;
            }
            let mut patterns: Vec<String> = base_urls
                .iter()
                .filter_map(|base| resolve_same_origin_url(base, raw))
                .collect();
            dedup_preserve(&mut patterns);
            if patterns.is_empty() {
                TargetResolution::Silent
            } else {
                TargetResolution::Refs(patterns)
            }
        }
        PlaywrightRequestTarget::Unreadable => TargetResolution::Warn,
    }
}

pub(super) fn push_warning_once(
    calls: &mut Vec<crate::codebase::ts_source::facts::domain::ProjectHttpCall>,
    warned_lines: &mut rustc_hash::FxHashSet<usize>,
    line: u32,
) {
    use crate::codebase::ts_source::facts::domain::ProjectHttpCall;
    let line = line as usize;
    if warned_lines.insert(line) {
        calls.push(ProjectHttpCall::Skipped(SkippedHttpHelperCall {
            line,
            reason: SkippedHttpHelperReason::PlaywrightRequest,
        }));
    }
}

pub(super) fn push_route_ref_once(refs: &mut Vec<RouteRef>, candidate: RouteRef) {
    if !refs.contains(&candidate) {
        refs.push(candidate);
    }
}

fn dedup_preserve(values: &mut Vec<String>) {
    let mut out = Vec::with_capacity(values.len());
    for value in values.drain(..) {
        if !out.contains(&value) {
            out.push(value);
        }
    }
    *values = out;
}

fn join_base_url_prefixed(base: &str, tail: &str) -> String {
    let prefix = no_mistakes_playwright::url::split_origin(base)
        .map(|(_, path)| path.trim_end_matches('/'))
        .unwrap_or("");
    format!("{prefix}{tail}")
}

fn parse_project_base(base: &str) -> Option<url::Url> {
    let parsed = if base.contains("${") {
        let (_, path) = no_mistakes_playwright::url::split_origin(base)?;
        if path.contains("${") {
            return None;
        }
        url::Url::parse(&format!("https://base.invalid{path}")).ok()?
    } else {
        url::Url::parse(base).ok()?
    };
    matches!(parsed.scheme(), "http" | "https").then_some(parsed)
}

fn format_url_path(target: &url::Url) -> String {
    match target.query() {
        Some(query) => format!("{}?{query}", target.path()),
        None => target.path().to_string(),
    }
}

fn resolve_relative_url(base: &str, raw: &str) -> Option<String> {
    let base_url = parse_project_base(base)?;
    let joined = if raw.starts_with(['.', '/', '?', '#']) {
        raw.to_string()
    } else {
        format!("./{raw}")
    };
    let target = base_url.join(&joined).ok()?;
    (target.origin() == base_url.origin()).then(|| format_url_path(&target))
}

fn is_valid_absolute_url(raw: &str) -> bool {
    if raw.starts_with("//") {
        url::Url::parse(&format!("http:{raw}")).is_ok()
    } else {
        url::Url::parse(raw).is_ok()
    }
}

fn resolve_same_origin_url(base: &str, raw: &str) -> Option<String> {
    let base_url = url::Url::parse(base).ok()?;
    if !matches!(base_url.scheme(), "http" | "https") {
        return None;
    }
    let target = if raw.starts_with("//") {
        base_url.join(raw).ok()?
    } else {
        url::Url::parse(raw).ok()?
    };
    (target.origin() == base_url.origin()).then(|| format_url_path(&target))
}
