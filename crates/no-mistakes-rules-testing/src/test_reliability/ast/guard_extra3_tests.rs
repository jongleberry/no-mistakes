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
    let unrelated = "const ci = Boolean(process.env.CI); void globalThis.fetch; if (ci) test.describe.configure({ mode: process.env.CI ? \"parallel\" : \"serial\" });";
    assert_eq!(serial_flags(unrelated), (false, false));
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
