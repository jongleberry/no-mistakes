use super::{Location, Shape, SourceDemand};
use oxc_allocator::Allocator;
use std::path::Path;

fn collect_demand(source: &str, filename: &str, demand: SourceDemand) -> (Vec<Location>, usize) {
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
    if demand.playwright_config || demand.vitest_config {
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

fn serial_flags(body: &str) -> (bool, bool) {
    let src = format!("import {{ test }} from \"@playwright/test\";\n{body}\n");
    let (locs, _) = collect_demand(&src, "spec.ts", pw_tests());
    let s = locs.iter().any(|l| matches!(l.shape, Shape::Serial(_)));
    let u = locs
        .iter()
        .any(|l| matches!(l.shape, Shape::UnreadSerial(_)));
    (s, u)
}

fn retry_flags(body: &str) -> (bool, bool) {
    let src = format!("import {{ test }} from \"@playwright/test\";\n{body}\n");
    let (locs, _) = collect_demand(&src, "spec.ts", pw_tests());
    let r = locs
        .iter()
        .any(|l| matches!(l.shape, Shape::Retry(_, Some(2))));
    let u = locs
        .iter()
        .any(|l| matches!(l.shape, Shape::UnreadRetry(..)));
    (r, u)
}

#[test]
fn computed_process_keys_and_iifes_preserve_safety() {
    for (body, want) in [
        (
            "const key = \"env\"; const ci = Boolean(process.env.CI); process[key].CI = \"\"; if (ci) test.describe.configure({ mode: process.env.CI ? \"parallel\" : \"serial\" });",
            (false, true),
        ),
        (
            "const ci = Boolean(process.env.CI); if (ci) (() => test.describe.configure({ mode: ci ? \"parallel\" : \"serial\" }))();",
            (false, false),
        ),
        (
            "const ci = Boolean(process.env.CI); if (ci) (function () { test.describe.configure({ mode: ci ? \"parallel\" : \"serial\" }); })();",
            (false, false),
        ),
        (
            "const ci = Boolean(process.env.CI); if (ci) (() => test.describe.configure({ mode: ci ? \"parallel\" : \"serial\" }))?.();",
            (false, true),
        ),
        (
            "const ci = Boolean(process.env.CI); declare function run(fn: () => void): void; if (ci) run(() => test.describe.configure({ mode: ci ? \"parallel\" : \"serial\" }));",
            (true, false),
        ),
        ("test.describe.configure({ mode: process.env.CI === true ? \"serial\" : \"parallel\" });", (false, true)),
        ("test.describe.configure({ mode: process.env.CI === 1 ? \"serial\" : \"parallel\" });", (false, true)),
        ("const { CI } = process.env; test.describe.configure({ mode: CI === true ? \"serial\" : \"parallel\" });", (false, true)),
        ("test.describe.configure({ mode: process.env.CI === \"true\" ? \"serial\" : \"parallel\" });", (true, false)),
        ("test.describe.configure({ mode: Boolean(process.env.CI) === true ? \"serial\" : \"parallel\" });", (true, false)),
    ] {
        assert_eq!(serial_flags(body), want, "{body}");
    }
}

#[test]
fn nested_array_provenance_is_indexed_once_per_symbol() {
    let props: String = (0..32).map(|i| format!("extra{i}: [], ")).collect();
    let calls: String = (0..32)
        .map(|i| format!("opts.extra{i}.push(0);\n"))
        .collect();
    let src = format!(
        "import {{ test }} from \"@playwright/test\";\nconst opts = {{ retries: 0, {props} }};\n{calls}test.describe.configure(opts);\n"
    );
    let (locs, visits) = collect_demand(&src, "spec.ts", pw_tests());
    assert_eq!(visits, 33);
    assert!(locs
        .iter()
        .any(|l| matches!(l.shape, Shape::Retry(_, Some(0)))));
    assert_eq!(
        retry_flags("const opts = { retries: 2, a: [], a: {} }; opts.a.push(0); test.describe.configure(opts);"),
        (false, true),
    );
    assert_eq!(
        retry_flags("const opts = { retries: 2, a: {}, a: [] }; opts.a.push(0); test.describe.configure(opts);"),
        (true, true),
    );
}

#[test]
fn conditional_module_return_preserves_earlier_cjs_export() {
    let cjs_pw = SourceDemand {
        playwright_config: true,
        ..Default::default()
    };
    let (locs, _) = collect_demand(
        "module.exports = { retries: 2 }; if (process.env.CI) return; module.exports = { retries: 0 };",
        "playwright.config.cjs",
        cjs_pw,
    );
    assert!(locs
        .iter()
        .any(|l| matches!(l.shape, Shape::UnreadRetry(..))));
    assert!(!locs
        .iter()
        .any(|l| matches!(l.shape, Shape::Retry(_, Some(2)))));
}

#[test]
fn env_objects_and_local_params_route_through_unanalyzable() {
    for body in [
        "test.describe.configure({ mode: process.env ? \"parallel\" : \"serial\", retries: process.env ? 0 : 2 });",
        "((ci) => test.describe.configure({ mode: ci ? \"serial\" : \"parallel\", retries: ci ? 2 : 0 }))(false);",
    ] {
        assert_eq!(serial_flags(body), (false, true), "serial: {body}");
        assert_eq!(retry_flags(body), (false, true), "retry: {body}");
    }
    for body in [
        "const env = process.env; test.describe.configure({ mode: env ? \"parallel\" : \"serial\" });",
        "test.describe.configure({ mode: import.meta.env ? \"parallel\" : \"serial\" });",
        "function f(ci: boolean) { test.describe.configure({ mode: ci ? \"serial\" : \"parallel\" }); } f(false);",
        "function f(...rest: unknown[]) { test.describe.configure({ mode: rest ? \"parallel\" : \"serial\" }); }",
    ] {
        assert_eq!(serial_flags(body), (false, true), "{body}");
    }
}

#[test]
fn guarded_project_rename_drops_stale_allowlist_name() {
    let pw = SourceDemand {
        playwright_config: true,
        ..Default::default()
    };
    let (locs, _) = collect_demand(
        "const project = { name: \"approved\", retries: 2 }; if (process.env.CI) project.name = \"current\"; export default { projects: [project] };",
        "playwright.config.ts",
        pw,
    );
    assert!(locs
        .iter()
        .any(|l| matches!(l.shape, Shape::Retry(_, Some(2)))));
    assert!(locs.iter().all(|l| l.project.is_none()));
    for src in [
        "const project = { name: \"approved\", retries: 2 }; if (process.env.CI) project.name = \"current\"; export default { projects: [!process.env.CI ? project : { name: \"other\", retries: 0 }] };",
        "const project = { name: \"approved\", retries: 2 }; if (process.env.CI) project.name = \"current\"; export default { projects: [{ ...project, name: \"approved\" }] };",
    ] {
        let (locs, _) = collect_demand(src, "playwright.config.ts", pw);
        let retry = locs
            .iter()
            .find(|l| matches!(l.shape, Shape::Retry(_, Some(2))))
            .expect("retry finding");
        assert_eq!(retry.project.as_deref(), Some("approved"), "{src}");
    }
}
