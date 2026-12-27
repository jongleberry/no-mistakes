use super::guard_extra4_tests::{collect_locs, retry_flags, serial_flags};
use super::{Location, Shape, SourceDemand};
use oxc_allocator::Allocator;
use std::path::Path;

fn collect_stats(src: &str) -> (Vec<Location>, [usize; 3]) {
    let path = Path::new("spec.ts");
    let allocator = Allocator::default();
    let source_type = no_mistakes_ts_facts::ast::source_type(path).expect("source type");
    let parsed = no_mistakes_ts_facts::ast::parse(path, &allocator, src, source_type);
    let built = oxc_semantic::SemanticBuilder::new()
        .with_build_nodes(true)
        .build(&parsed.program);
    let ls = std::iter::once(0)
        .chain(src.match_indices('\n').map(|(o, _)| o + 1))
        .collect();
    let mut c = super::Collector {
        bindings: super::bindings::Bindings::new(&parsed.program, &built.semantic, false, true),
        demand: SourceDemand {
            playwright_tests: true,
            ..Default::default()
        },
        line_starts: ls,
        locations: Vec::new(),
        read_constants: super::configs::ReadConstants::default(),
    };
    c.collect_calls();
    let rc = &c.read_constants;
    (
        c.locations,
        [
            rc.fn_cache.assign_call_arg_visits.get(),
            rc.exit_stmt_visits.get(),
            rc.fn_cache.alias_binding_visits.get(),
        ],
    )
}

#[test]
fn object_assign_passthrough_is_cached_per_call() {
    let args: String = (0..32).map(|_| ", opts").collect();
    let src = format!(
        "import {{ test }} from \"@playwright/test\";\nconst opts = {{ retries: 0 }};\nObject.assign({{}}{args});\ntest.describe.configure(opts);\n"
    );
    let (locs, [assign_visits, _, _]) = collect_stats(&src);
    assert_eq!(assign_visits, 32, "expected single scan of assign args");
    assert!(locs
        .iter()
        .any(|l| matches!(l.shape, Shape::Retry(_, Some(0)))));
    assert!(!locs
        .iter()
        .any(|l| matches!(l.shape, Shape::UnreadRetry(..))));
}

#[test]
fn do_while_body_exit_summary_is_cached_across_while_test_calls() {
    let stmts: String = (0..32).map(|i| format!("  const x{i} = 0;\n")).collect();
    let calls: String = (0..32)
        .map(|_| "test.describe.configure({ retries: 0 }), ")
        .collect();
    let src = format!(
        "import {{ test }} from \"@playwright/test\";\ndo {{\n{stmts}}} while (({calls}false));\n"
    );
    let (locs, [_, exit_visits, _]) = collect_stats(&src);
    assert!(
        exit_visits <= 70,
        "expected O(N) exit stmt visits, got {exit_visits}"
    );
    assert!(locs
        .iter()
        .any(|l| matches!(l.shape, Shape::Retry(_, Some(0)))));
    assert!(!locs
        .iter()
        .any(|l| matches!(l.shape, Shape::UnreadRetry(..))));
}

#[test]
fn deferred_commonjs_writes_before_chosen_export_are_not_pruned() {
    let pw = SourceDemand {
        playwright_config: true,
        ..Default::default()
    };
    for src in [
        "function enable() { module.exports.retries = 2; } module.exports = { retries: 0 }; enable();",
        "const enable = () => { module.exports.retries = 2; }; module.exports = { retries: 0 }; enable();",
        "function enable() { module.exports = { retries: 2 }; } module.exports = { retries: 0 }; enable();",
    ] {
        let locs = collect_locs(src, "playwright.config.cjs", pw);
        let unread = locs
            .iter()
            .any(|l| matches!(l.shape, Shape::UnreadRetry(..)));
        let zero = locs
            .iter()
            .any(|l| matches!(l.shape, Shape::Retry(_, Some(0))));
        assert_eq!((unread, zero), (true, false), "{src}");
    }
    let clean = "module.exports = { retries: 2 }; module.exports = { retries: 0 };";
    let locs = collect_locs(clean, "playwright.config.cjs", pw);
    let unread = locs
        .iter()
        .any(|l| matches!(l.shape, Shape::UnreadRetry(..)));
    let zero = locs
        .iter()
        .any(|l| matches!(l.shape, Shape::Retry(_, Some(0))));
    assert_eq!((unread, zero), (false, true), "{clean}");
}

#[test]
fn destructuring_alias_targets_are_expanded_once_per_declaration() {
    let keys: String = (0..32).map(|i| format!("p{i}, ")).collect();
    let props: String = (0..32).map(|i| format!("p{i}: opts, ")).collect();
    let src = format!(
        "import {{ test }} from \"@playwright/test\";\nconst opts = {{ retries: 0 }};\nconst {{ {keys} }} = {{ {props} }};\ntest.describe.configure(opts);\n"
    );
    let (locs, [_, _, binding_visits]) = collect_stats(&src);
    assert_eq!(
        binding_visits, 32,
        "expected single expansion of destructuring alias bindings"
    );
    assert!(locs
        .iter()
        .any(|l| matches!(l.shape, Shape::Retry(_, Some(0)))));
    assert!(!locs
        .iter()
        .any(|l| matches!(l.shape, Shape::UnreadRetry(..))));
    let mutated = "const opts = { retries: 2 }; const { p0, p1 } = { p0: opts, p1: opts }; p1.retries = 0; test.describe.configure(opts);";
    assert_eq!(retry_flags(mutated), (false, true));
}

#[test]
fn nested_block_exit_summaries_are_reused_across_ancestors() {
    let open = "{ ".repeat(32);
    let close = " }".repeat(32);
    let src = format!(
        "import {{ test }} from \"@playwright/test\";\n{open}test.describe.configure({{ retries: 0 }});{close}\n"
    );
    let (locs, [_, exit_visits, _]) = collect_stats(&src);
    assert!(
        exit_visits <= 40,
        "expected O(N) exit stmt visits across nested blocks, got {exit_visits}"
    );
    assert!(locs
        .iter()
        .any(|l| matches!(l.shape, Shape::Retry(_, Some(0)))));
    assert!(!locs
        .iter()
        .any(|l| matches!(l.shape, Shape::UnreadRetry(..))));
    let early = "function run() { { if (process.env.CI) { return; } } { test.describe.configure({ mode: 'serial' }); } }";
    assert_eq!(serial_flags(early), (false, true));
}
