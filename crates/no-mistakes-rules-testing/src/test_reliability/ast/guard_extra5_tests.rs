use super::guard_extra4_tests::{collect_with_visits, retry_flags, serial_flags};
use super::{Location, Shape, SourceDemand};
use oxc_allocator::Allocator;
use std::path::Path;

fn collect_ast(source: &str, filename: &str, demand: SourceDemand) -> Vec<Location> {
    let path = Path::new(filename);
    let allocator = Allocator::default();
    let source_type = no_mistakes_ts_facts::ast::source_type(path).expect("source type");
    let parsed = no_mistakes_ts_facts::ast::parse(path, &allocator, source, source_type);
    let built = oxc_semantic::SemanticBuilder::new()
        .with_build_nodes(true)
        .build(&parsed.program);
    super::collect(demand, source, &parsed.program, &built.semantic)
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
        let (locs, _, prop_visits, _) = collect_with_visits(&src, "spec.ts", pw);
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
fn setter_provenance_prevents_narrowing_property_writes() {
    assert_eq!(
        retry_flags("const opts = { retries: 2, set reset(value) { this.retries = 0; } }; opts.reset = true; test.describe.configure(opts);"),
        (false, true),
    );
    let cross = "const opts = { mode: 'serial', set retries(value) { this.mode = 'parallel'; } }; opts.retries = 0; test.describe.configure(opts);";
    assert_eq!((serial_flags(cross).0, retry_flags(cross).1), (false, true));
    assert_eq!(
        retry_flags(
            "const opts = { retries: 2 }; opts.timeout = 5000; test.describe.configure(opts);"
        ),
        (true, true),
    );
    let vt = SourceDemand {
        vitest_config: true,
        ..Default::default()
    };
    let pw = SourceDemand {
        playwright_config: true,
        ..Default::default()
    };
    for (src, file, demand) in [
        ("const cfg = { test: { retry: 2, set reset(value) { this.retry = 0; } } }; cfg.test.reset = true; export default cfg;", "vitest.config.ts", vt),
        ("module.exports = { retries: 2, set reset(value) { this.retries = 0; } }; module.exports.reset = true;", "playwright.config.cjs", pw),
    ] {
        let locs = collect_ast(src, file, demand);
        let unread = locs.iter().any(|l| matches!(l.shape, Shape::UnreadRetry(..)));
        let stale = locs.iter().any(|l| matches!(l.shape, Shape::Retry(_, Some(2))));
        assert_eq!((unread, stale), (true, false), "{src}");
    }
}

#[test]
fn cjs_returns_and_expr_steps_cover_control_flow() {
    let pw = SourceDemand {
        playwright_tests: true,
        ..Default::default()
    };
    let cfg = SourceDemand {
        playwright_config: true,
        ..Default::default()
    };
    let clean_s = include_str!("../../../../../test-cases/rules/test-no-retries/fixture/configure-and-exports/tests/configure-step-expr-clean.spec.ts");
    let uncert_s = include_str!("../../../../../test-cases/rules/test-no-retries/fixture/ast-unit/configure-step-expr-uncertain.spec.ts");
    let clean_r = include_str!("../../../../../test-cases/rules/test-no-retries/fixture/configure-and-exports/playwright/cjs-control-flow-returns-clean.config.cjs");
    let unread_r = include_str!("../../../../../test-cases/rules/test-no-retries/fixture/ast-unit/cjs-control-flow-returns-unread.config.cjs");
    for (src, name, demand, want) in [
        (clean_s, "step-clean.spec.ts", pw, (false, false)),
        (uncert_s, "step-uncertain.spec.ts", pw, (false, true)),
        (clean_r, "ret-clean.config.cjs", cfg, (true, false)),
        (unread_r, "ret-unread.config.cjs", cfg, (false, true)),
    ] {
        let locs = collect_ast(src, name, demand);
        let got = (
            locs.iter()
                .any(|l| matches!(l.shape, Shape::Serial(_) | Shape::Retry(_, Some(0)))),
            locs.iter()
                .any(|l| matches!(l.shape, Shape::UnreadSerial(_) | Shape::UnreadRetry(..))),
        );
        assert_eq!(got, want, "{name}");
    }
}

#[test]
fn enclosing_choices_are_cached_across_single_call_helper_chains() {
    let pw = SourceDemand {
        playwright_tests: true,
        ..Default::default()
    };
    let configures = "test.describe.configure({ retries: 0 });\n".repeat(32);
    let chain: String = (1..=32)
        .map(|i| format!("function f{i}() {{ f{}(); }}\n", i - 1))
        .collect();
    let src = format!(
        "import {{ test }} from \"@playwright/test\";\nfunction f0() {{\n{configures}}}\n{chain}f32();\n"
    );
    let (locs, _, _, steps) = collect_with_visits(&src, "spec.ts", pw);
    assert!(steps <= 200, "expected linear walks, got {steps}");
    let got = (
        locs.iter()
            .any(|l| matches!(l.shape, Shape::Retry(_, Some(0)))),
        locs.iter()
            .any(|l| matches!(l.shape, Shape::UnreadRetry(..))),
    );
    assert_eq!(got, (true, false));
    let g =
        "test.describe.configure({ mode: process.env.CI ? 'parallel' : 'serial' });\n".repeat(8);
    let guarded = format!("function f0() {{\n{g}}}\nfunction f1() {{ f0(); }}\nfunction f2() {{ f1(); }}\nif (process.env.CI) {{ f2(); }}");
    assert_eq!(serial_flags(&guarded), (false, false));
    let cycle = "function f1() { test.describe.configure({ mode: 'serial' }); f0(); } function f0() { f1(); test.describe.configure({ mode: 'serial' }); } f0();";
    assert_eq!(serial_flags(cycle), (true, false));
    assert_eq!(serial_flags("function f0() { test.describe.configure({ mode: process.env.CI ? 'parallel' : 'serial' }); f1(); } function f1() { f0(); }"), (false, true));
}
