use super::{Location, Shape, SourceDemand};
use oxc_allocator::Allocator;
use std::path::Path;

fn collect_with_array_visits(
    source: &str,
    filename: &str,
    demand: SourceDemand,
) -> (Vec<Location>, usize) {
    let path = Path::new(filename);
    let allocator = Allocator::default();
    let source_type = no_mistakes_ts_facts::ast::source_type(path).expect("source type");
    let parsed = no_mistakes_ts_facts::ast::parse(path, &allocator, source, source_type);
    let built = oxc_semantic::SemanticBuilder::new()
        .with_build_nodes(true)
        .build(&parsed.program);
    let ls = std::iter::once(0)
        .chain(source.match_indices('\n').map(|(o, _)| o + 1))
        .collect();
    let mut c = super::Collector {
        bindings: super::bindings::Bindings::new(&parsed.program, &built.semantic, false, true),
        demand,
        line_starts: ls,
        locations: Vec::new(),
        read_constants: super::configs::ReadConstants::default(),
    };
    if demand.vitest_config || demand.playwright_config {
        c.collect_config(&parsed.program, demand);
    }
    if demand.playwright_tests {
        c.collect_calls();
    }
    (c.locations, c.read_constants.array_prop_visits.get())
}

fn pw_tests() -> SourceDemand {
    SourceDemand {
        playwright_tests: true,
        ..Default::default()
    }
}

fn pw_config() -> SourceDemand {
    SourceDemand {
        playwright_config: true,
        ..Default::default()
    }
}

fn serial_flags(body: &str) -> (bool, bool) {
    let src = format!("import {{ test }} from \"@playwright/test\";\n{body}\n");
    let (locs, _) = collect_with_array_visits(&src, "spec.ts", pw_tests());
    let s = locs.iter().any(|l| matches!(l.shape, Shape::Serial(_)));
    let u = locs
        .iter()
        .any(|l| matches!(l.shape, Shape::UnreadSerial(_)));
    (s, u)
}

fn retry_flags(body: &str) -> (bool, bool) {
    let src = format!("import {{ test }} from \"@playwright/test\";\n{body}\n");
    let (locs, _) = collect_with_array_visits(&src, "spec.ts", pw_tests());
    let r = locs
        .iter()
        .any(|l| matches!(l.shape, Shape::Retry(_, Some(2))));
    let u = locs
        .iter()
        .any(|l| matches!(l.shape, Shape::UnreadRetry(..)));
    (r, u)
}

#[test]
fn global_and_imported_process_writes_invalidate_correlation() {
    for body in [
        "const ci = Boolean(process.env.CI); globalThis.process.env.CI = \"\"; if (ci) test.describe.configure({ mode: process.env.CI ? \"parallel\" : \"serial\", retries: process.env.CI ? 0 : 2 });",
        "const ci = Boolean(process.env.CI); global.process.env.CI = \"\"; if (ci) test.describe.configure({ mode: process.env.CI ? \"parallel\" : \"serial\" });",
        "const ci = Boolean(process.env.CI); const g = globalThis; g.process.env.CI = \"\"; if (ci) test.describe.configure({ mode: process.env.CI ? \"parallel\" : \"serial\" });",
        "import { env } from \"node:process\"; const ci = Boolean(process.env.CI); env.CI = \"\"; if (ci) test.describe.configure({ mode: process.env.CI ? \"parallel\" : \"serial\" });",
        "const ci = Boolean(process.env.CI); const p = require(\"node:process\"); p.env.CI = \"\"; if (ci) test.describe.configure({ mode: process.env.CI ? \"parallel\" : \"serial\" });",
    ] {
        assert_eq!(serial_flags(body), (false, true), "{body}");
    }
    let global_retry = "const ci = Boolean(process.env.CI); globalThis.process.env.CI = \"\"; if (ci) test.describe.configure({ mode: process.env.CI ? \"parallel\" : \"serial\", retries: process.env.CI ? 0 : 2 });";
    assert_eq!(retry_flags(global_retry), (false, true));
}

#[test]
fn dynamic_process_imports_escaped_require_and_chained_globals_fail_closed() {
    let repro = "async function run() { const { env } = await import(\"node:process\"); const ci = Boolean(process.env.CI); env.CI = \"\"; if (ci) test.describe.configure({ mode: process.env.CI ? \"parallel\" : \"serial\", retries: process.env.CI ? 0 : 2 }); }";
    assert_eq!(serial_flags(repro), (false, true));
    assert_eq!(retry_flags(repro), (false, true));

    for body in [
        "async function run(mod: string) { await import(mod); const ci = Boolean(process.env.CI); if (ci) test.describe.configure({ mode: process.env.CI ? \"parallel\" : \"serial\" }); }",
        "const r = require; r(\"node:process\"); const ci = Boolean(process.env.CI); if (ci) test.describe.configure({ mode: process.env.CI ? \"parallel\" : \"serial\" });",
        "const m = \"node:process\"; require(m); const ci = Boolean(process.env.CI); if (ci) test.describe.configure({ mode: process.env.CI ? \"parallel\" : \"serial\" });",
        "import { createRequire } from \"node:module\"; const ci = Boolean(process.env.CI); if (ci) test.describe.configure({ mode: process.env.CI ? \"parallel\" : \"serial\" });",
        "const ci = Boolean(process.env.CI); globalThis.globalThis.process.env.CI = \"\"; if (ci) test.describe.configure({ mode: process.env.CI ? \"parallel\" : \"serial\" });",
    ] {
        assert_eq!(serial_flags(body), (false, true), "{body}");
    }

    for clean in [
        "async function run() { await import(\"./helper\"); const ci = Boolean(process.env.CI); if (ci) test.describe.configure({ mode: process.env.CI ? \"parallel\" : \"serial\" }); }",
        "const h = require(\"./helper\"); const ci = Boolean(process.env.CI); if (ci) test.describe.configure({ mode: process.env.CI ? \"parallel\" : \"serial\" });",
    ] {
        assert_eq!(serial_flags(clean), (false, false), "{clean}");
    }
}

#[test]
fn process_load_env_file_and_unsafe_members_invalidate_correlation() {
    let repro = "const ci = Boolean(process.env.CI); process.loadEnvFile(\".env\"); if (!ci) test.describe.configure({ mode: process.env.CI ? \"serial\" : \"parallel\", retries: process.env.CI ? 2 : 0 });";
    assert_eq!(serial_flags(repro), (false, true));
    assert_eq!(retry_flags(repro), (false, true));

    for body in [
        "const ci = Boolean(process.env.CI); const load = process.loadEnvFile; load(\".env\"); if (!ci) test.describe.configure({ mode: process.env.CI ? \"serial\" : \"parallel\" });",
        "const ci = Boolean(process.env.CI); const { loadEnvFile } = process; loadEnvFile(\".env\"); if (!ci) test.describe.configure({ mode: process.env.CI ? \"serial\" : \"parallel\" });",
        "const ci = Boolean(process.env.CI); process.getBuiltinModule(\"node:process\").env.CI = \"\"; if (ci) test.describe.configure({ mode: process.env.CI ? \"parallel\" : \"serial\" });",
    ] {
        assert_eq!(serial_flags(body), (false, true), "{body}");
    }

    let safe = "const ci = Boolean(process.env.CI); const dir = process.cwd(); void process.platform; if (ci) test.describe.configure({ mode: process.env.CI ? \"parallel\" : \"serial\" });";
    assert_eq!(serial_flags(safe), (false, false));
}

#[test]
fn require_methods_module_require_and_eval_invalidate_correlation() {
    let repro = "const ci = Boolean(process.env.CI); require.call(null, \"node:process\").env.CI = \"\"; if (ci) test.describe.configure({ mode: process.env.CI ? \"parallel\" : \"serial\", retries: process.env.CI ? 0 : 2 });";
    assert_eq!(serial_flags(repro), (false, true));
    assert_eq!(retry_flags(repro), (false, true));

    for body in [
        "const ci = Boolean(process.env.CI); require.apply(null, [\"node:process\"]).env.CI = \"\"; if (ci) test.describe.configure({ mode: process.env.CI ? \"parallel\" : \"serial\" });",
        "const ci = Boolean(process.env.CI); require.bind(null)(\"node:process\").env.CI = \"\"; if (ci) test.describe.configure({ mode: process.env.CI ? \"parallel\" : \"serial\" });",
        "const ci = Boolean(process.env.CI); module.require(\"node:process\").env.CI = \"\"; if (ci) test.describe.configure({ mode: process.env.CI ? \"parallel\" : \"serial\" });",
        "const ci = Boolean(process.env.CI); eval(\"process.env.CI = ''\"); if (ci) test.describe.configure({ mode: process.env.CI ? \"parallel\" : \"serial\" });",
        "const ci = Boolean(process.env.CI); globalThis.eval(\"process.env.CI = ''\"); if (ci) test.describe.configure({ mode: process.env.CI ? \"parallel\" : \"serial\" });",
        "const ci = Boolean(process.env.CI); new Function(\"process.env.CI = ''\")(); if (ci) test.describe.configure({ mode: process.env.CI ? \"parallel\" : \"serial\" });",
        "const ci = Boolean(process.env.CI); globalThis.Function(\"process.env.CI = ''\")(); if (ci) test.describe.configure({ mode: process.env.CI ? \"parallel\" : \"serial\" });",
    ] {
        assert_eq!(serial_flags(body), (false, true), "{body}");
    }

    for clean in [
        "const p = require.resolve(\"./helper\"); const ci = Boolean(process.env.CI); if (ci) test.describe.configure({ mode: process.env.CI ? \"parallel\" : \"serial\" });",
        "const ci = Boolean(process.env.CI); module.exports = { ok: true }; if (ci) test.describe.configure({ mode: process.env.CI ? \"parallel\" : \"serial\" });",
    ] {
        assert_eq!(serial_flags(clean), (false, false), "{clean}");
    }
}

#[test]
fn destructuring_and_loop_writes_invalidate_const_and_cjs_configs() {
    for body in [
        "const opts = { retries: 2 }; ({ retries: opts.retries } = { retries: 0 }); test.describe.configure(opts);",
        "const opts = { retries: 2 }; [opts.retries] = [0]; test.describe.configure(opts);",
        "const opts = { retries: 2 }; for (opts.retries of [0]) {} test.describe.configure(opts);",
    ] {
        assert_eq!(retry_flags(body), (false, true), "{body}");
    }
    for src in [
        "module.exports = { retries: 2 }; ({ retries: module.exports.retries } = { retries: 0 });",
        "module.exports = { retries: 2 }; for (module.exports.retries of [0]) {}",
    ] {
        let (locs, _) = collect_with_array_visits(src, "playwright.config.cjs", pw_config());
        let unread = locs
            .iter()
            .any(|l| matches!(l.shape, Shape::UnreadRetry(..)));
        let stale = locs
            .iter()
            .any(|l| matches!(l.shape, Shape::Retry(_, Some(2))));
        assert_eq!((unread, stale), (true, false), "{src}");
    }
}

#[test]
fn cjs_nested_arrays_are_cached_and_respect_last_duplicate_key() {
    let extras: String = (0..32).map(|i| format!("extra{i}: [], ")).collect();
    let pushes: String = (0..32)
        .map(|i| format!("module.exports.extra{i}.push(0);\n"))
        .collect();
    let src = format!("module.exports = {{ retries: 0, {extras} }};\n{pushes}");
    let (locs, prop_visits) = collect_with_array_visits(&src, "playwright.config.cjs", pw_config());
    assert_eq!(prop_visits, 33, "expected single scan of object properties");
    assert!(locs
        .iter()
        .any(|l| matches!(l.shape, Shape::Retry(_, Some(0)))));

    let dup = "module.exports = { retries: 2, a: [], a: {} };\nmodule.exports.a.push(0);\n";
    let (locs, _) = collect_with_array_visits(dup, "playwright.config.cjs", pw_config());
    assert!(locs
        .iter()
        .any(|l| matches!(l.shape, Shape::UnreadRetry(..))));
    assert!(!locs
        .iter()
        .any(|l| matches!(l.shape, Shape::Retry(_, Some(2)))));
}
