//! Per-domain scanners and reverse-index builders for the non-selector
//! entries of [`no_mistakes_core::tests::configured_plan_candidates::CoverageHints`].
//! Each domain scans removed diff lines (subtracting added lines) and runs
//! one parallel AST pass over discovered tests. Exact-string matching for v1.

use no_mistakes_core::tests::diff_parser::DiffFile;
use rayon::prelude::*;
use std::collections::{BTreeMap, HashSet};
use std::hash::Hash;
use std::path::PathBuf;

mod dependents;
mod extract;
mod queue_scan;
pub(super) use dependents::{build_dependents, DependentDomains, RouteDependentConfig};
use queue_scan::{scan_addbulk_names_kinded, scan_queue_add_calls, scan_queue_defining_shapes};

/// `(binding, kind, name)` triple identifying a removed (or test-dependent)
/// queue identifier. `binding` is `Some` only for `.add(...)` jobs, where it
/// scopes the job to a specific queue instance (`emailQueue` vs
/// `billingQueue`). Worker and factory shapes don't carry a binding.
type QueueIdent = (Option<String>, String, String);

// Route literals: navigation helpers and JSX route attributes only.
// Verb calls (`app.get`, `client.get`, …) are owned by the HTTP arm so a
// removed `client.get('/dashboard')` is not double-counted as a route
// rename. The `href=`/`to=` arm covers `<Link href="/old">`,
// `<a href="/old">`, and the React Router `to=` shape, which the
// dependency graph records as `RouteRef`s.
const ROUTE_LITERAL_PATTERN: &str = concat!(
    r#"(?:\b(?:redirect|push|replace|prefetch|navigate|goto)"#,
    r#"(?:<[^>]+>)?\s*\(\s*['"`](?P<value>/[^'"`{}$\s]*)['"`]"#,
    r#"|\b(?:href|to)\s*=\s*['"`](?P<jsx>/[^'"`{}$\s]*)['"`])"#,
);

// HTTP call literals. The optional `<...>` allows typed clients like
// `client.get<User>("/api/users")` to match the same way the AST
// extractor sees them. `route` covers the chained backend shape
// `app.route('/api/x').get(handler)` — the dependency graph treats those
// the same way `app.get` would, so the rename hint follows suit.
const HTTP_LITERAL_PATTERN: &str = concat!(
    r#"(?:\bfetch|\.\s*(?:get|post|put|patch|delete|head|options|route))"#,
    r#"(?:<[^>]+>)?\s*\(\s*['"`](?P<value>/[^'"`{}$\s]*)['"`]"#,
);

pub(super) const QUEUE_KIND_JOB: &str = "job";
pub(super) const QUEUE_KIND_QUEUE: &str = "queue";

pub(super) fn removed_route_paths_per_file(
    diff_files: &[DiffFile],
) -> BTreeMap<PathBuf, Vec<String>> {
    scan_string_domain(diff_files, ROUTE_LITERAL_PATTERN, &["value", "jsx"])
}

pub(super) fn removed_http_paths_per_file(
    diff_files: &[DiffFile],
) -> BTreeMap<PathBuf, Vec<String>> {
    scan_string_domain(diff_files, HTTP_LITERAL_PATTERN, &["value"])
}

pub(super) fn removed_queue_jobs_per_file(
    diff_files: &[DiffFile],
) -> BTreeMap<PathBuf, Vec<QueueIdent>> {
    // Two queue identifier kinds:
    //   - JOB pairs carry the binding of the `.add(...)` call (so two queues
    //     that happen to share a job name don't get conflated).
    //   - QUEUE entries (worker / factory) carry no binding.
    let jobs = scan_queue_add_calls(diff_files);
    let bulk = scan_addbulk_names_kinded(diff_files);
    let queues = scan_queue_defining_shapes(diff_files);
    merge_per_file(jobs.into_iter().chain(bulk).chain(queues))
}

pub(super) fn collect_truly_removed<T: Eq + Hash + Clone>(
    removed_only: Vec<T>,
    removed_with_ctx: Vec<T>,
    context_only: &HashSet<T>,
    added_only: &HashSet<T>,
    added_with_ctx: &HashSet<T>,
) -> Vec<T> {
    let mut truly_removed = Vec::new();
    let mut seen = HashSet::new();
    for item in removed_only {
        if !added_only.contains(&item) && seen.insert(item.clone()) {
            truly_removed.push(item);
        }
    }
    for item in removed_with_ctx {
        if !context_only.contains(&item)
            && !added_with_ctx.contains(&item)
            && seen.insert(item.clone())
        {
            truly_removed.push(item);
        }
    }
    truly_removed
}

pub(super) fn merge_per_file<T: Ord>(
    items: impl IntoIterator<Item = (PathBuf, Vec<T>)>,
) -> BTreeMap<PathBuf, Vec<T>> {
    let mut out: BTreeMap<PathBuf, Vec<T>> = BTreeMap::new();
    for (path, values) in items {
        out.entry(path).or_default().extend(values);
    }
    for values in out.values_mut() {
        values.sort();
        values.dedup();
    }
    out
}

pub(super) fn scan_regex_per_file<T: Ord + Send>(
    diff_files: &[DiffFile],
    pattern: &str,
    scan: impl Fn(&regex::Regex, &DiffFile) -> Option<(PathBuf, Vec<T>)> + Sync,
) -> BTreeMap<PathBuf, Vec<T>> {
    let Ok(re) = regex::Regex::new(pattern) else {
        return BTreeMap::new();
    };
    merge_per_file(
        diff_files
            .par_iter()
            .filter_map(|df| scan(&re, df))
            .collect::<Vec<_>>(),
    )
}

fn scan_string_domain(
    diff_files: &[DiffFile],
    pattern: &str,
    capture_names: &[&str],
) -> BTreeMap<PathBuf, Vec<String>> {
    if diff_files.is_empty() {
        return BTreeMap::new();
    }
    scan_regex_per_file(diff_files, pattern, |re, df| {
        truly_removed_strings(re, capture_names, df)
    })
}

fn truly_removed_strings(
    re: &regex::Regex,
    capture_names: &[&str],
    df: &DiffFile,
) -> Option<(PathBuf, Vec<String>)> {
    if df.removed_lines.is_empty() {
        return None;
    }
    // Two passes: the single-line scan over `-` lines alone catches the
    // common case without picking up values that only appear on context.
    // The "removed ∪ context" scan over the hunk's source order catches
    // multi-line statements like `router.push(\n  "/old"\n);` where the
    // literal sits on a `-` line but the surrounding call shape lives on
    // context. Anything surfacing only through the context-augmented pass
    // is verified not to appear in a context-only scan.
    let removed_only = scan_lines(re, capture_names, &df.removed_lines);
    let context_only: HashSet<String> = scan_lines(re, capture_names, &df.context_lines)
        .into_iter()
        .collect();
    let removed_with_ctx = scan_lines(re, capture_names, &df.removed_with_context_in_order());
    // For the `-`-only pass, only `+` lines count as still-present; for the
    // multi-line pass, added∪context suppresses values still reachable.
    let added_only: HashSet<String> = scan_lines(re, capture_names, &df.added_lines)
        .into_iter()
        .collect();
    let added_with_ctx: HashSet<String> =
        scan_lines(re, capture_names, &df.added_with_context_in_order())
            .into_iter()
            .collect();
    let truly_removed = collect_truly_removed(
        removed_only,
        removed_with_ctx,
        &context_only,
        &added_only,
        &added_with_ctx,
    );
    (!truly_removed.is_empty()).then(|| (df.path.clone(), truly_removed))
}

fn scan_lines(re: &regex::Regex, capture_names: &[&str], lines: &[String]) -> Vec<String> {
    let joined = lines.join("\n");
    let mut out: Vec<String> = Vec::new();
    for caps in re.captures_iter(&joined) {
        for name in capture_names {
            if let Some(m) = caps.name(name) {
                let value = m.as_str();
                if !value.is_empty() {
                    out.push(value.to_string());
                }
            }
        }
    }
    out
}
