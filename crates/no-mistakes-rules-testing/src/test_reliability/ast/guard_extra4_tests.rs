use super::{Location, Shape, SourceDemand};
use oxc_allocator::Allocator;
use std::path::Path;

fn collect_locs(source: &str, filename: &str, demand: SourceDemand) -> Vec<Location> {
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
    c.locations
}

fn retry_flags(body: &str) -> (bool, bool) {
    let src = format!("import {{ test }} from \"@playwright/test\";\n{body}\n");
    let demand = SourceDemand {
        playwright_tests: true,
        ..Default::default()
    };
    let locs = collect_locs(&src, "spec.ts", demand);
    let r = locs
        .iter()
        .any(|l| matches!(l.shape, Shape::Retry(_, Some(2))));
    let u = locs
        .iter()
        .any(|l| matches!(l.shape, Shape::UnreadRetry(..)));
    (r, u)
}

#[test]
fn prototype_writes_invalidate_const_and_cjs_configs() {
    for body in [
        "const opts = { retries: 2 }; opts.__proto__ = { set reset(value) { this.retries = 0; } }; opts.reset = true; test.describe.configure(opts);",
        "const opts = { retries: 2 }; opts[\"__proto__\"] = { set reset(value) { this.retries = 0; } }; opts.reset = true; test.describe.configure(opts);",
        "const opts = { retries: 2 }; opts.constructor.prototype.reset = 1; test.describe.configure(opts);",
    ] {
        assert_eq!(retry_flags(body), (false, true), "{body}");
    }

    let cjs = "module.exports = { retries: 2 }; module.exports.__proto__ = { set reset(value) { this.retries = 0; } }; module.exports.reset = true;";
    let pw = SourceDemand {
        playwright_config: true,
        ..Default::default()
    };
    let locs = collect_locs(cjs, "playwright.config.cjs", pw);
    let unread = locs
        .iter()
        .any(|l| matches!(l.shape, Shape::UnreadRetry(..)));
    let stale = locs
        .iter()
        .any(|l| matches!(l.shape, Shape::Retry(_, Some(2))));
    assert_eq!((unread, stale), (true, false), "{cjs}");

    let vitest = "const cfg = { test: { retry: 2 } }; cfg.test.__proto__ = { set reset(value) { this.retry = 0; } }; cfg.test.reset = true; export default cfg;";
    let vt = SourceDemand {
        vitest_config: true,
        ..Default::default()
    };
    let locs = collect_locs(vitest, "vitest.config.ts", vt);
    let unread = locs
        .iter()
        .any(|l| matches!(l.shape, Shape::UnreadRetry(..)));
    let stale = locs
        .iter()
        .any(|l| matches!(l.shape, Shape::Retry(_, Some(2))));
    assert_eq!((unread, stale), (true, false), "{vitest}");
}
