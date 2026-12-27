use super::{Location, Shape, SourceDemand};
use oxc_allocator::Allocator;
use std::path::Path;

fn collect_with_visits(
    source: &str,
    filename: &str,
    demand: SourceDemand,
) -> (Vec<Location>, usize, usize) {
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
        bindings: super::bindings::Bindings::new(
            &parsed.program,
            &built.semantic,
            demand.vitest_globals,
            demand.playwright_tests || demand.vitest_config || demand.playwright_config,
        ),
        demand,
        line_starts: ls,
        locations: Vec::new(),
        read_constants: super::configs::ReadConstants::default(),
    };
    if demand.vitest_config || demand.playwright_config {
        c.collect_config(&parsed.program, demand);
    }
    if demand.standard_tests || demand.playwright_tests {
        c.collect_calls();
    }
    (
        c.locations,
        c.read_constants.fn_cache.config_entry_prop_visits.get(),
        c.read_constants.fn_cache.assign_source_prop_visits.get(),
    )
}

fn collect_with_entry_visits(
    source: &str,
    filename: &str,
    demand: SourceDemand,
) -> (Vec<Location>, usize) {
    let (locs, entry_visits, _) = collect_with_visits(source, filename, demand);
    (locs, entry_visits)
}

fn collect_locs(source: &str, filename: &str, demand: SourceDemand) -> Vec<Location> {
    collect_with_entry_visits(source, filename, demand).0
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

fn serial_flags(body: &str) -> (bool, bool) {
    let src = format!("import {{ test }} from \"@playwright/test\";\n{body}\n");
    let demand = SourceDemand {
        playwright_tests: true,
        ..Default::default()
    };
    let locs = collect_locs(&src, "spec.ts", demand);
    let s = locs.iter().any(|l| matches!(l.shape, Shape::Serial(_)));
    let u = locs
        .iter()
        .any(|l| matches!(l.shape, Shape::UnreadSerial(_)));
    (s, u)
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

#[test]
fn config_properties_are_indexed_once_across_configure_calls() {
    let extras: String = (0..32).map(|i| format!("extra{i}: 0, ")).collect();
    let calls: String = (0..32)
        .map(|_| "test.describe.configure(opts);\n")
        .collect();
    let src = format!(
        "import {{ test }} from \"@playwright/test\";\nconst opts = {{ retries: 0, {extras} }};\n{calls}"
    );
    let pw = SourceDemand {
        playwright_tests: true,
        ..Default::default()
    };
    let (locs, visits) = collect_with_entry_visits(&src, "spec.ts", pw);
    assert_eq!(
        visits, 33,
        "expected single scan of config entry properties"
    );
    assert!(locs
        .iter()
        .any(|l| matches!(l.shape, Shape::Retry(_, Some(0)))));

    let dup = "import { test } from \"@playwright/test\";\nconst opts = { retries: 2, retries: 0 };\ntest.describe.configure(opts);\n";
    let locs = collect_locs(dup, "spec.ts", pw);
    assert!(locs
        .iter()
        .any(|l| matches!(l.shape, Shape::Retry(_, Some(0)))));
    assert!(!locs
        .iter()
        .any(|l| matches!(l.shape, Shape::Retry(_, Some(2)))));
}

#[test]
fn deferred_and_loop_reads_observe_later_const_writes() {
    for (body, want) in [
        ("const opts = { retries: 2 }; function configure() { test.describe.configure(opts); } opts.retries = 0; configure();", (false, true)),
        ("const opts = { retries: 2 }; const configure = () => test.describe.configure(opts); opts.retries = 0; configure();", (false, true)),
        ("const opts = { retries: 2 }; for (let i = 0; i < 2; i++) { test.describe.configure(opts); opts.retries = 0; }", (false, true)),
        ("function run() { const opts = { retries: 2 }; test.describe.configure(opts); opts.retries = 0; } run();", (true, false)),
    ] {
        assert_eq!(retry_flags(body), want, "{body}");
    }
}

#[test]
fn standard_test_only_detects_static_process_imports() {
    let std_only = SourceDemand {
        standard_tests: true,
        ..Default::default()
    };
    let bad = "import { test } from \"vitest\";\nimport { env } from \"node:process\";\nconst ci = Boolean(process.env.CI);\nenv.CI = \"\";\nif (ci) test(\"example\", { retry: process.env.CI ? 0 : 2 }, () => {});\n";
    let locs = collect_locs(bad, "example.test.ts", std_only);
    let unread = locs
        .iter()
        .any(|l| matches!(l.shape, Shape::UnreadRetry(..)));
    let zero = locs
        .iter()
        .any(|l| matches!(l.shape, Shape::Retry(_, Some(0))));
    assert_eq!((unread, zero), (true, false));

    let clean = "import { test } from \"vitest\";\nimport { type ProcessEnv } from \"node:process\";\nconst ci = Boolean(process.env.CI);\nif (ci) test(\"example\", { retry: process.env.CI ? 0 : 2 }, () => {});\n";
    let locs = collect_locs(clean, "example.test.ts", std_only);
    let unread = locs
        .iter()
        .any(|l| matches!(l.shape, Shape::UnreadRetry(..)));
    let zero = locs
        .iter()
        .any(|l| matches!(l.shape, Shape::Retry(_, Some(0))));
    assert_eq!((unread, zero), (false, true));
}

#[test]
fn accessor_member_reads_and_destructuring_invalidate_alias_containers() {
    for body in [
        "const opts = { retries: 2 }; const box = { opts, get reset() { this.opts.retries = 0; return true; } }; if (box.reset) {} test.describe.configure(opts);",
        "const opts = { retries: 2 }; const box = { opts, get reset() { this.opts.retries = 0; return true; } }; const { reset } = box; test.describe.configure(opts);",
        "const opts = { retries: 2 }; const box = { opts, get reset() { this.opts.retries = 0; return true; } }; const v = box.reset; test.describe.configure(opts);",
        "const opts = { retries: 2 }; if (({ opts, get reset() { this.opts.retries = 0; return true; } }).reset) {} test.describe.configure(opts);",
        "const opts = { retries: 2 }; const box = { opts, get reset() { this.opts.retries = 0; return true; } }; const alias = box; if (alias.reset) {} test.describe.configure(opts);",
    ] {
        assert_eq!(retry_flags(body), (false, true), "{body}");
    }
}

#[test]
fn env_and_plain_object_aliases_allow_depth_one_reads() {
    for body in [
        "const { env } = process; test.describe.configure({ mode: env.CI ? 'parallel' : (env.CI ? 'serial' : 'parallel') });",
        "const flags = { ci: Boolean(process.env.CI) }; const alias = flags; test.describe.configure({ mode: flags.ci ? 'parallel' : (alias.ci ? 'serial' : 'parallel') });",
    ] {
        assert_eq!(retry_flags(body), (false, false), "{body}");
    }
}

#[test]
fn object_wrapper_safety_is_cached_per_object_expression() {
    let props: String = (0..32).map(|i| format!("p{i}: opts, ")).collect();
    let pw = SourceDemand {
        playwright_tests: true,
        ..Default::default()
    };
    for body in [
        format!("const opts = {{ retries: 0 }}; const box = {{ {props} }}; test.describe.configure(opts);"),
        format!("const opts = {{ retries: 0 }}; ({{ ...{{ {props} }} }}); test.describe.configure(opts);"),
    ] {
        let src = format!("import {{ test }} from \"@playwright/test\";\n{body}\n");
        let (locs, _, prop_visits) = collect_with_visits(&src, "spec.ts", pw);
        assert!(
            prop_visits <= 33,
            "expected O(N) object-wrapper property visits, got {prop_visits}"
        );
        assert!(locs
            .iter()
            .any(|l| matches!(l.shape, Shape::Retry(_, Some(0)))));
        assert!(!locs
            .iter()
            .any(|l| matches!(l.shape, Shape::UnreadRetry(..))));
    }
    let getter_props: String = (0..8).map(|i| format!("p{i}: opts, ")).collect();
    let body = format!("const opts = {{ retries: 2 }}; const box = {{ {getter_props} get reset() {{ this.opts.retries = 0; return true; }} }}; if (box.reset) {{}} test.describe.configure(opts);");
    assert_eq!(retry_flags(&body), (false, true));
}

#[test]
fn env_comparisons_against_boolean_expressions_route_through_unanalyzable() {
    for body in [
        "test.describe.configure({ mode: process.env.CI === Boolean(process.env.OTHER) ? 'serial' : 'parallel' });",
        "test.describe.configure({ mode: Boolean(process.env.OTHER) === process.env.CI ? 'serial' : 'parallel' });",
        "const flag = Boolean(process.env.OTHER); test.describe.configure({ mode: process.env.CI === flag ? 'serial' : 'parallel' });",
        "test.describe.configure({ mode: process.env.CI === !process.env.OTHER ? 'serial' : 'parallel' });",
        "test.describe.configure({ mode: process.env.CI === (process.env.OTHER === '1') ? 'serial' : 'parallel' });",
    ] {
        assert_eq!(serial_flags(body), (false, true), "{body}");
    }
    assert_eq!(
        serial_flags("for (const mode of ['ci', 'local']) { if (process.env.MODE === mode) test.describe.configure({ mode: 'serial' }); }"),
        (true, false),
    );
}

#[test]
fn object_assign_passthrough_is_cached_per_call() {
    let args: String = (0..32).map(|_| ", opts").collect();
    let src = format!(
        "import {{ test }} from \"@playwright/test\";\nconst opts = {{ retries: 0 }};\nObject.assign({{}}{args});\ntest.describe.configure(opts);\n"
    );
    let path = Path::new("spec.ts");
    let allocator = Allocator::default();
    let source_type = no_mistakes_ts_facts::ast::source_type(path).expect("source type");
    let parsed = no_mistakes_ts_facts::ast::parse(path, &allocator, &src, source_type);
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
    assert_eq!(
        c.read_constants.fn_cache.assign_call_arg_visits.get(),
        32,
        "expected single scan of Object.assign source arguments"
    );
    assert!(c
        .locations
        .iter()
        .any(|l| matches!(l.shape, Shape::Retry(_, Some(0)))));
    assert!(!c
        .locations
        .iter()
        .any(|l| matches!(l.shape, Shape::UnreadRetry(..))));
}

#[test]
fn ts_import_equals_process_invalidates_env_correlation() {
    let val = "import p = require('node:process'); const ci = Boolean(process.env.CI); p.env.CI = ''; if (ci) test.describe.configure({ mode: process.env.CI ? 'parallel' : 'serial', retries: process.env.CI ? 0 : 2 });";
    assert_eq!(serial_flags(val), (false, true));
    assert_eq!(retry_flags(val), (false, true));

    let exp = "export import p = require('node:process'); const ci = Boolean(process.env.CI); p.env.CI = ''; if (ci) test.describe.configure({ mode: process.env.CI ? 'parallel' : 'serial' });";
    assert_eq!(serial_flags(exp), (false, true));

    let type_only = "import type p = require('node:process'); const ci = Boolean(process.env.CI); if (ci) test.describe.configure({ mode: process.env.CI ? 'parallel' : 'serial' });";
    assert_eq!(serial_flags(type_only), (false, false));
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
    let path = Path::new("spec.ts");
    let allocator = Allocator::default();
    let source_type = no_mistakes_ts_facts::ast::source_type(path).expect("source type");
    let parsed = no_mistakes_ts_facts::ast::parse(path, &allocator, &src, source_type);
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
    let visits = c.read_constants.exit_stmt_visits.get();
    assert!(visits <= 70, "expected O(N) exit stmt visits, got {visits}");
    assert!(c
        .locations
        .iter()
        .any(|l| matches!(l.shape, Shape::Retry(_, Some(0)))));
    assert!(!c
        .locations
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
