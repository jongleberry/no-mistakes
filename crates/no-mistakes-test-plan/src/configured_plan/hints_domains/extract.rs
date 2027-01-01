use super::dependents::{DependentDomains, PerTestExtraction, RouteDependentConfig};
use super::{QueueIdent, QUEUE_KIND_JOB, QUEUE_KIND_QUEUE};
use no_mistakes_core::ast::with_program;
use no_mistakes_core::codebase::ts_source::byte_offset_to_line;
use no_mistakes_core::playwright::playwright_tests::{
    build_call_context_index, CallContext, TestOccurrenceScope, TestPolicy, TestStatus,
};
use std::collections::HashMap;
use std::path::Path;

const QUEUE_FACTORY_PATTERN: &str = concat!(
    r#"(?:\bcreateQueue\s*\(\s*['"`](?P<create>[^'"`{}$\s]+)['"`]|"#,
    r#"\bnew\s+Queue\s*\(\s*['"`](?P<queue>[^'"`{}$\s]+)['"`])"#,
);

fn factory_regex() -> Option<&'static regex::Regex> {
    static FACTORY_REGEX: std::sync::OnceLock<Option<regex::Regex>> = std::sync::OnceLock::new();
    FACTORY_REGEX
        .get_or_init(|| regex::Regex::new(QUEUE_FACTORY_PATTERN).ok())
        .as_ref()
}

pub(super) fn extract_for_test(
    path: &Path,
    domains: &DependentDomains,
    route_config: &RouteDependentConfig,
) -> PerTestExtraction {
    let Ok(source) = std::fs::read_to_string(path) else {
        return PerTestExtraction::default();
    };
    // Parse each test file at most once; route/queue/http extraction all
    // operate on the same `Program`, so any combination of enabled domains
    // pays exactly one parse per file. Parse failures are swallowed
    // (best-effort augmentation).
    with_program(path, &source, |program, source| {
        let mut out = PerTestExtraction::default();
        if domains.routes {
            // Use the occurrence variant so we can mirror what
            // `analyze_test_occurrences` does: drop URLs whose enclosing
            // `test.skip(...)` / `TeardownHook` would have been filtered
            // out of `Edge::Route`. Pass through the project's configured
            // navigation helpers so `navigateTo(page, "/x")` (and similar
            // wrappers) participate in the reverse index — the normal
            // analyzer already does this.
            let policy = TestPolicy::default();
            let mut urls: Vec<String> =
                no_mistakes_core::playwright::playwright_urls::extract_playwright_url_occurrences_from_program(
                    program, source, &route_config.navigation_helpers,
                )
                .into_iter()
                .filter(|occ| policy.allows(occ.status))
                .filter(|occ| occ.scope != TestOccurrenceScope::TeardownHook)
                .flat_map(|occ| no_mistakes_core::playwright::url::navigation_paths(&occ.value, &route_config.base_urls))
                .collect();
            urls.sort();
            urls.dedup();
            out.routes = urls;
        }
        // Both HTTP and queue branches reuse the same per-call line→context
        // map so a single AST walk picks up the same `TestPolicy` and
        // `TeardownHook` filter the selector and route reverse indexes apply
        // — keeping spec-internal calls in `test.skip(...)` / teardown out of
        // the dependent set without parsing the program twice per test file.
        let needs_context = domains.queues || domains.http;
        let context_index = if needs_context {
            build_call_context_index(program, source)
        } else {
            HashMap::new()
        };
        let policy = TestPolicy::default();
        if domains.queues {
            let usage =
                no_mistakes_core::codebase::ts_queues::usage::extract_queue_usage_from_program(
                    program, source, None,
                );
            let mut pairs: Vec<QueueIdent> = Vec::new();
            for enqueue in &usage.enqueue_calls {
                if !line_allowed(&context_index, enqueue.line, policy) {
                    continue;
                }
                if let Some(job) = enqueue.job.as_ref() {
                    let binding = if enqueue.binding.is_empty() {
                        None
                    } else {
                        Some(enqueue.binding.clone())
                    };
                    pairs.push((binding, QUEUE_KIND_JOB.to_string(), job.clone()));
                }
            }
            for worker in &usage.worker_declarations {
                if !line_allowed(&context_index, worker.line, policy) {
                    continue;
                }
                if let Some(name) = worker.queue_name.as_ref() {
                    pairs.push((None, QUEUE_KIND_QUEUE.to_string(), name.clone()));
                }
            }
            // Factories: `createQueue('x')` and `new Queue('x')` are not part
            // of `extract_queue_usage_from_program`'s output today, so a
            // targeted regex picks them up directly from the test source and
            // shares the same line→context filter as the AST-derived calls.
            // The regex is static, so cache it across the per-test parallel
            // pass instead of recompiling per file.
            if let Some(factory_re) = factory_regex() {
                for caps in factory_re.captures_iter(source) {
                    let Some(full) = caps.get(0) else { continue };
                    let line = byte_offset_to_line(source, full.start());
                    if !line_allowed(&context_index, line, policy) {
                        continue;
                    }
                    if let Some(m) = caps.name("create").or_else(|| caps.name("queue")) {
                        pairs.push((None, QUEUE_KIND_QUEUE.to_string(), m.as_str().to_string()));
                    }
                }
            }
            pairs.sort();
            pairs.dedup();
            out.queues = pairs;
        }
        if domains.http {
            // No backend-prefix filter: a test's `fetch('/api/foo')` should
            // match a backend that removed that exact path even when the
            // project has not declared backend prefixes via config.
            let calls =
                no_mistakes_core::codebase::ts_http_calls::extract_http_calls_from_program(
                    program, source, &[""],
                );
            let mut paths: Vec<String> = calls
                .into_iter()
                .filter(|c| line_allowed(&context_index, c.line, policy))
                .map(|c| c.path)
                .collect();
            paths.sort();
            paths.dedup();
            out.http = paths;
        }
        out
    })
    .unwrap_or_default()
}

fn line_allowed(context_index: &HashMap<u32, CallContext>, line: u32, policy: TestPolicy) -> bool {
    let ctx = context_index.get(&line).copied();
    let status = ctx.map(|c| c.status).unwrap_or(TestStatus::Active);
    let scope = ctx.map(|c| c.scope).unwrap_or(TestOccurrenceScope::File);
    policy.allows(status) && scope != TestOccurrenceScope::TeardownHook
}
