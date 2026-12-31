use crate::codebase::ts_routes::refs::{PlaywrightRequestTarget, RouteRef};
use crate::fetch::types::{SkippedHttpHelperCall, SkippedHttpHelperReason};
use crate::playwright::analysis::context::TestProjectDiscovery;
use std::path::Path;

pub(super) enum TargetResolution {
    Refs { patterns: Vec<String>, warn: bool },
    Warn,
    Silent,
}

pub(super) fn applicable_projects<'a>(
    root: &Path,
    path: &Path,
    projects: &'a [TestProjectDiscovery],
) -> Vec<&'a TestProjectDiscovery> {
    use crate::codebase::ts_resolver::normalize_path;
    use crate::playwright::fsutil::{relative_string, slash_path};
    let norm = normalize_path(path);
    let (rel, abs) = (relative_string(root, &norm), slash_path(&norm));
    let under: Vec<_> = projects
        .iter()
        .filter_map(|p| {
            let dir = normalize_path(&p.test_dir);
            norm.starts_with(&dir).then_some((p, dir))
        })
        .collect();
    let matched: Vec<_> = under
        .iter()
        .filter(|(p, dir)| p.selected(&rel, &relative_string(dir, &norm), &abs).is_some())
        .map(|(p, _)| *p)
        .collect();
    if !matched.is_empty() {
        return matched;
    }
    if !under.is_empty() {
        return under.into_iter().map(|(p, _)| p).collect();
    }
    projects.iter().collect()
}

pub(super) struct BaseUrlInfo<'a> {
    pub(super) urls: Vec<&'a str>,
    pub(super) any_missing: bool,
    pub(super) any_unreadable: bool,
}

pub(super) fn base_urls_for<'a>(projects: &[&'a TestProjectDiscovery]) -> BaseUrlInfo<'a> {
    let mut urls: Vec<&'a str> = projects
        .iter()
        .filter_map(|p| p.context.base_url.as_deref())
        .collect();
    urls.sort_unstable();
    urls.dedup();
    let any_missing = projects.is_empty()
        || projects.iter().any(|p| p.context.base_url.is_none());
    let any_unreadable = projects.iter().any(|p| {
        p.context
            .unreadable_browser_settings
            .iter()
            .any(|r| r.key == "baseURL")
            || p.context
                .base_url
                .as_deref()
                .is_some_and(|b| !has_readable_origin(b))
    });
    BaseUrlInfo { urls, any_missing, any_unreadable }
}

pub(super) fn resolve_target(
    target: &PlaywrightRequestTarget,
    base: &BaseUrlInfo<'_>,
) -> TargetResolution {
    match target {
        PlaywrightRequestTarget::RootRelative(pattern) => {
            if crate::codebase::ts_routes::refs::should_skip(pattern) {
                TargetResolution::Warn
            } else {
                TargetResolution::Refs { patterns: vec![pattern.clone()], warn: false }
            }
        }
        PlaywrightRequestTarget::BaseUrlPrefixed(tail) => {
            let mut patterns: Vec<String> = base.urls.iter()
                .filter(|b| has_readable_origin(b))
                .map(|b| join_base_url_prefixed(b, tail))
                .collect();
            if base.any_missing && !base.any_unreadable {
                patterns.push(tail.clone());
            }
            dedup_preserve(&mut patterns);
            TargetResolution::Refs { patterns, warn: base.any_unreadable }
        }
        PlaywrightRequestTarget::Relative(raw) => {
            let mut patterns: Vec<String> = base.urls.iter().filter_map(|b| resolve_relative_url(b, raw)).collect();
            dedup_preserve(&mut patterns);
            if patterns.is_empty() { TargetResolution::Warn } else { TargetResolution::Refs { patterns, warn: base.any_missing || base.any_unreadable } }
        }
        PlaywrightRequestTarget::ContextUrl(raw) | PlaywrightRequestTarget::AbsoluteUrl(raw) => {
            // A context-relative request may be local even without a project origin.
            let uncertain = base.any_unreadable
                || (base.any_missing && matches!(target, PlaywrightRequestTarget::ContextUrl(_)));
            if !is_valid_absolute_url(raw) {
                return TargetResolution::Warn;
            }
            let mut patterns: Vec<String> = base.urls.iter().filter_map(|b| resolve_same_origin_url(b, raw)).collect();
            dedup_preserve(&mut patterns);
            if !patterns.is_empty() {
                TargetResolution::Refs { patterns, warn: uncertain }
            } else if uncertain {
                TargetResolution::Warn
            } else {
                TargetResolution::Silent
            }
        }
        PlaywrightRequestTarget::Unreadable => TargetResolution::Warn,
    }
}

pub(super) fn push_warning_once(
    calls: &mut Vec<crate::codebase::ts_source::facts::domain::ProjectHttpCall>,
    warned_lines: &mut rustc_hash::FxHashSet<usize>,
    line: u32,
    failure: Option<std::sync::Arc<str>>,
) {
    use crate::codebase::ts_source::facts::domain::ProjectHttpCall;
    let line = line as usize;
    if warned_lines.insert(line) {
        calls.push(ProjectHttpCall::Skipped(SkippedHttpHelperCall {
            line,
            reason: SkippedHttpHelperReason::PlaywrightRequest(failure),
        }));
    }
}

pub(super) fn push_route_ref_once(refs: &mut Vec<RouteRef>, candidate: RouteRef) {
    if !refs.contains(&candidate) {
        refs.push(candidate);
    }
}

fn has_readable_origin(base: &str) -> bool {
    url::Url::parse(base).ok().is_some_and(|u| matches!(u.scheme(), "http" | "https"))
}

fn dedup_preserve(values: &mut Vec<String>) {
    let mut out = Vec::with_capacity(values.len());
    for value in values.drain(..) { if !out.contains(&value) { out.push(value); } }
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
        if path.contains("${") { return None; }
        url::Url::parse(&format!("https://base.invalid{path}")).ok()?
    } else {
        url::Url::parse(base).ok()?
    };
    matches!(parsed.scheme(), "http" | "https").then_some(parsed)
}

fn format_url_path(target: &url::Url) -> String {
    target.query().map_or_else(|| target.path().to_string(), |q| format!("{}?{q}", target.path()))
}

fn resolve_relative_url(base: &str, raw: &str) -> Option<String> {
    let base_url = parse_project_base(base)?;
    let joined = if raw.starts_with(['.', '/', '?', '#']) { raw.to_string() } else { format!("./{raw}") };
    let target = base_url.join(&joined).ok()?;
    (target.origin() == base_url.origin()).then(|| format_url_path(&target))
}

fn is_valid_absolute_url(raw: &str) -> bool {
    if raw.starts_with("//") { url::Url::parse(&format!("http:{raw}")).is_ok() } else { url::Url::parse(raw).is_ok() }
}

fn resolve_same_origin_url(base: &str, raw: &str) -> Option<String> {
    let base_url = url::Url::parse(base).ok().filter(|u| matches!(u.scheme(), "http" | "https"))?;
    let target = if raw.starts_with("//") { base_url.join(raw).ok()? } else { url::Url::parse(raw).ok()? };
    (target.origin() == base_url.origin()).then(|| format_url_path(&target))
}
