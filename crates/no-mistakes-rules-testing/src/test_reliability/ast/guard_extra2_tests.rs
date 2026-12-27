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
        bindings: super::bindings::Bindings::new(&parsed.program, &built.semantic, false, true),
        demand,
        line_starts: ls,
        locations: Vec::new(),
        read_constants: super::configs::ReadConstants::default(),
    };
    if demand.playwright_tests {
        c.collect_calls();
    }
    let fc = &c.read_constants.fn_cache;
    (
        c.locations,
        fc.external_fn_ref_visits.get(),
        fc.assign_source_prop_visits.get(),
    )
}

fn pw_tests() -> SourceDemand {
    SourceDemand {
        playwright_tests: true,
        ..Default::default()
    }
}

fn serial_flags(body: &str) -> (bool, bool) {
    let src = format!("import {{ test }} from \"@playwright/test\";\n{body}\n");
    let (locs, _, _) = collect_with_visits(&src, "spec.ts", pw_tests());
    let s = locs.iter().any(|l| matches!(l.shape, Shape::Serial(_)));
    let u = locs
        .iter()
        .any(|l| matches!(l.shape, Shape::UnreadSerial(_)));
    (s, u)
}

fn retry_flags(body: &str) -> (bool, bool) {
    let src = format!("import {{ test }} from \"@playwright/test\";\n{body}\n");
    let (locs, _, _) = collect_with_visits(&src, "spec.ts", pw_tests());
    let r = locs
        .iter()
        .any(|l| matches!(l.shape, Shape::Retry(_, Some(2))));
    let u = locs
        .iter()
        .any(|l| matches!(l.shape, Shape::UnreadRetry(..)));
    (r, u)
}

#[test]
fn destructuring_loop_and_container_env_writes_invalidate_correlation() {
    for body in [
        "const ci = Boolean(process.env.CI); ({ CI: process.env.CI } = { CI: \"\" }); if (ci) test.describe.configure({ mode: process.env.CI ? \"parallel\" : \"serial\" });",
        "const ci = Boolean(process.env.CI); [process.env.CI] = [\"\"]; if (ci) test.describe.configure({ mode: process.env.CI ? \"parallel\" : \"serial\" });",
        "const ci = Boolean(process.env.CI); for (process.env.CI of [\"\"]) {} if (ci) test.describe.configure({ mode: process.env.CI ? \"parallel\" : \"serial\" });",
        "const ci = Boolean(process.env.CI); const box = { env: process.env }; box.env.CI = \"\"; if (ci) test.describe.configure({ mode: process.env.CI ? \"parallel\" : \"serial\" });",
    ] {
        assert_eq!(serial_flags(body), (false, true), "{body}");
    }
}

#[test]
fn object_assign_source_and_spread_accessors_fail_closed() {
    for body in [
        "const opts = { retries: 2 }; Object.assign({}, { opts, get reset() { this.opts.retries = 0; return 0; } }); test.describe.configure(opts);",
        "const opts = { retries: 2 }; const box = { opts, get reset() { this.opts.retries = 0; return 0; } }; Object.assign({}, box); test.describe.configure(opts);",
        "const opts = { retries: 2 }; ({ ...{ opts, get reset() { this.opts.retries = 0; return 0; } } }); test.describe.configure(opts);",
    ] {
        assert_eq!(retry_flags(body), (false, true), "{body}");
    }
}

#[test]
fn named_callback_boundaries_preserve_guards_or_report_uncertain() {
    for (body, want) in [
        (
            "const ci = Boolean(process.env.CI); function group() { test.describe.configure({ mode: ci ? \"parallel\" : \"serial\" }); } if (ci) test.describe(\"group\", group);",
            (false, false),
        ),
        (
            "const ci = Boolean(process.env.CI); const group = () => test.describe.configure({ mode: ci ? \"parallel\" : \"serial\" }); if (ci) test.describe(\"group\", group);",
            (false, false),
        ),
        (
            "const ci = Boolean(process.env.CI); function group() { test.describe.configure({ mode: ci ? \"parallel\" : \"serial\" }); } if (ci) test.describe(\"a\", group); if (ci) test.describe(\"b\", group);",
            (false, true),
        ),
        (
            "const ci = Boolean(process.env.CI); declare function run(fn: () => void): void; function group() { test.describe.configure({ mode: ci ? \"parallel\" : \"serial\" }); } if (ci) run(group);",
            (false, true),
        ),
    ] {
        assert_eq!(serial_flags(body), want, "{body}");
    }
}

#[test]
fn external_callback_param_classification_is_cached_per_function() {
    let configures: String = (0..32)
        .map(|_| "  test.describe.configure({ mode: ci ? \"serial\" : \"parallel\" });\n")
        .collect();
    let calls: String = (0..32).map(|_| "group(false);\n").collect();
    let src = format!(
        "import {{ test }} from \"@playwright/test\";\nfunction group(ci: boolean) {{\n{configures}}}\n{calls}export {{ group }};\n"
    );
    let (locs, visits, _) = collect_with_visits(&src, "spec.ts", pw_tests());
    assert!(visits <= 33, "expected O(N) visits, got {visits}");
    assert!(locs.iter().any(|l| matches!(l.shape, Shape::Serial(_))));
}

#[test]
fn assign_source_caching_ident_spread_and_for_init_guards() {
    let extras: String = (0..32).map(|i| format!("extra{i}: 0, ")).collect();
    let assigns: String = (0..32).map(|_| "Object.assign({}, source);\n").collect();
    let src = format!("import {{ test }} from \"@playwright/test\";\nconst opts = {{ retries: 0 }};\nconst source = {{ opts, {extras} }};\n{assigns}test.describe.configure(opts);\n");
    let (locs, _, prop_visits) = collect_with_visits(&src, "spec.ts", pw_tests());
    assert!(
        prop_visits <= 33,
        "expected O(N) prop visits, got {prop_visits}"
    );
    assert!(locs
        .iter()
        .any(|l| matches!(l.shape, Shape::Retry(_, Some(0)))));
    assert_eq!(
        retry_flags("const opts = { retries: 2 }; const source = { opts, get reset() { this.opts.retries = 0; return 0; } }; const copy = { ...source }; test.describe.configure(opts);"),
        (false, true),
    );
    let for_init = "const ci = Boolean(process.env.CI); if (ci) { for (let unused = test.describe.configure({ mode: ci ? \"parallel\" : \"serial\", retries: ci ? 0 : 2 }); false;) {} }";
    assert_eq!(serial_flags(for_init), (false, false));
    assert_eq!(retry_flags(for_init), (false, false));
    assert_eq!(
        serial_flags("const ci = Boolean(process.env.CI); if (ci) { for (test.describe.configure({ mode: ci ? \"parallel\" : \"serial\" }); false;) {} }"),
        (false, false),
    );
    assert_eq!(
        serial_flags("if (process.env.RUN_TESTS) test.describe.configure({ mode: process.env.CI === true ? \"serial\" : \"parallel\" });"),
        (false, true),
    );
    assert_eq!(
        serial_flags("if (process.env.RUN_TESTS) { if (process.env.CI === true) { test.describe.configure({ mode: \"serial\" }); } }"),
        (false, true),
    );
    let do_break = "const ci = Boolean(process.env.CI); do { if (!ci) break; } while (test.describe.configure({ mode: ci ? \"parallel\" : \"serial\", retries: ci ? 0 : 2 }));";
    assert_eq!(serial_flags(do_break), (false, true));
    assert_eq!(retry_flags(do_break), (false, true));
    let log_env = "const env = process.env || {}; const ci = Boolean(process.env.CI); env.CI = \"\"; if (ci) test.describe.configure({ mode: process.env.CI ? \"parallel\" : \"serial\", retries: process.env.CI ? 0 : 2 });";
    assert_eq!(
        (serial_flags(log_env), retry_flags(log_env)),
        ((false, true), (false, true))
    );
}

#[test]
fn recursive_callbacks_import_meta_writes_and_inline_callbacks_are_safe() {
    assert_eq!(
        retry_flags("function group() { test.describe.configure({ retries: 0 }); group(); }"),
        (false, false),
    );
    for (body, want) in [
        (
            "function group() { test.describe.configure({ mode: process.env.CI ? \"parallel\" : \"serial\" }); group(); }",
            (false, true),
        ),
        (
            "function a() { test.describe.configure({ mode: process.env.CI ? \"parallel\" : \"serial\" }); b(); } function b() { a(); }",
            (false, true),
        ),
        (
            "import.meta.env = { CI: \"1\" }; const ci = Boolean(import.meta.env.CI); import.meta.env.CI = \"\"; if (ci) test.describe.configure({ mode: import.meta.env.CI ? \"parallel\" : \"serial\" });",
            (false, true),
        ),
        (
            "const ci = Boolean(import.meta.env.CI); if (ci) test.describe.configure({ mode: import.meta.env.CI ? \"parallel\" : \"serial\" });",
            (false, false),
        ),
        (
            "const ci = Boolean(process.env.CI); if (ci) [0].forEach(() => test.describe.configure({ mode: ci ? \"parallel\" : \"serial\" }));",
            (false, true),
        ),
    ] {
        assert_eq!(serial_flags(body), want, "{body}");
    }
}
