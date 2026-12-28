use super::{Location, Shape, SourceDemand};
use oxc_allocator::Allocator;
use std::path::Path;

fn collect_demand(source: &str, filename: &str, demand: SourceDemand) -> Vec<Location> {
    let path = Path::new(filename);
    let allocator = Allocator::default();
    let source_type = no_mistakes_ts_facts::ast::source_type(path).expect("source type");
    let parsed = no_mistakes_ts_facts::ast::parse(path, &allocator, source, source_type);
    let built = oxc_semantic::SemanticBuilder::new()
        .with_build_nodes(true)
        .build(&parsed.program);
    super::collect(demand, source, &parsed.program, &built.semantic)
}

fn pw_tests() -> SourceDemand {
    SourceDemand {
        playwright_tests: true,
        ..Default::default()
    }
}

fn retry_flags_for(src: &str, filename: &str, demand: SourceDemand) -> (bool, bool) {
    let locs = collect_demand(src, filename, demand);
    let r = locs
        .iter()
        .any(|l| matches!(l.shape, Shape::Retry(_, Some(2))));
    let u = locs
        .iter()
        .any(|l| matches!(l.shape, Shape::UnreadRetry(..)));
    (r, u)
}

fn retry_flags(body: &str) -> (bool, bool) {
    let src = format!("import {{ test }} from \"@playwright/test\";\n{body}\n");
    retry_flags_for(&src, "spec.ts", pw_tests())
}

fn serial_flags(body: &str) -> (bool, bool) {
    let src = format!("import {{ test }} from \"@playwright/test\";\n{body}\n");
    let locs = collect_demand(&src, "spec.ts", pw_tests());
    let s = locs.iter().any(|l| matches!(l.shape, Shape::Serial(_)));
    let u = locs
        .iter()
        .any(|l| matches!(l.shape, Shape::UnreadSerial(_)));
    (s, u)
}

fn run_collector(src: &str, file: &str, demand: SourceDemand) -> (Vec<Location>, [usize; 4]) {
    let path = Path::new(file);
    let alloc = Allocator::default();
    let st = no_mistakes_ts_facts::ast::source_type(path).expect("source type");
    let parsed = no_mistakes_ts_facts::ast::parse(path, &alloc, src, st);
    let built = oxc_semantic::SemanticBuilder::new()
        .with_build_nodes(true)
        .build(&parsed.program);
    let ls = std::iter::once(0)
        .chain(src.match_indices('\n').map(|(o, _)| o + 1))
        .collect();
    let mut c = super::Collector {
        bindings: super::bindings::Bindings::new(&parsed.program, &built.semantic, false, true),
        demand,
        line_starts: ls,
        locations: Vec::new(),
        read_constants: super::configs::ReadConstants::default(),
    };
    c.collect_calls();
    let rc = &c.read_constants;
    let s = [
        rc.primitive_prop_visits.get(),
        rc.write_scans.get(),
        rc.destructured_prop_visits.get(),
        rc.exit_stmt_visits.get(),
    ];
    (c.locations, s)
}

#[test]
fn primitive_member_properties_are_indexed_once_per_symbol() {
    let source = include_str!(
        "../../../../../test-cases/rules/test-no-retries/fixture/configure-and-exports/tests/configure-many-primitive-reads-clean.spec.ts"
    );
    let (locs, [prop_visits, write_scans, _, _]) = run_collector(
        source,
        "configure-many-primitive-reads-clean.spec.ts",
        pw_tests(),
    );
    assert_eq!((prop_visits, write_scans, locs.len()), (33, 1, 1));
    assert!(matches!(
        locs[0].shape,
        Shape::Retry("Playwright retries", Some(0))
    ));
    for (body, want) in [
        ("const opts = { retries: 2, key: 0, key: { x: 1 } }; mutate(opts.key); test.describe.configure(opts);", (false, true)),
        ("const opts = { retries: 2, key: { x: 1 }, key: 0 }; mutate(opts.key); test.describe.configure(opts);", (true, false)),
        ("const proto = { get reset() { return true; } }; const opts = { retries: 2, __proto__: proto }; opts.reset; test.describe.configure(opts);", (false, true)),
        ("const opts = { retries: 2, toString() { this.retries = 0; return \"opts\"; } }; console.log(\"%s\", opts); test.describe.configure(opts);", (false, true)),
        ("const opts = { retries: 2, toString: () => { opts.retries = 0; return \"opts\"; } }; console.log(\"%s\", opts); test.describe.configure(opts);", (false, true)),
        ("const opts = { retries: 2, nested: { toString() { opts.retries = 0; return \"x\"; } } }; console.log(opts); test.describe.configure(opts);", (false, true)),
        ("const opts = { retries: 2 }; opts.toString = function () { this.retries = 0; return \"opts\"; }; console.log(\"%s\", opts); test.describe.configure(opts);", (false, true)),
        ("const opts = { retries: 2, key: 0 }; opts.key = { x: 1 }; mutate(opts.key); test.describe.configure(opts);", (false, true)),
        ("const opts = { retries: 2, [Symbol.iterator]() { this.retries = 0; return [this][Symbol.iterator](); } }; const c = [...opts]; test.describe.configure(opts);", (false, true)),
        ("const opts = { retries: 2, [Symbol.iterator]() { this.retries = 0; return [this][Symbol.iterator](); } }; const [a] = opts; test.describe.configure(opts);", (false, true)),
        ("const opts = { retries: 2, [Symbol.iterator]() { this.retries = 0; return [this][Symbol.iterator](); } }; fn(...opts); test.describe.configure(opts);", (false, true)),
        ("const opts = { retries: 2 }; Object.assign({ set options(o: any) { o.retries = 0; } }, { options: opts }); test.describe.configure(opts);", (false, true)),
        ("const opts = { retries: 2 }; Object.assign({ __proto__: {} }, { options: opts }); test.describe.configure(opts);", (false, true)),
        ("const opts = { retries: 2 }; test.describe.configure(opts); opts.retries = 0;", (true, false)),
    ] {
        assert_eq!(retry_flags(body), want, "{body}");
    }
    let cjs_pw = SourceDemand {
        playwright_config: true,
        ..Default::default()
    };
    let vitest_cfg = SourceDemand {
        vitest_config: true,
        ..Default::default()
    };
    for (src, file, demand) in [
        ("module.exports = { retries: 2, toString() { this.retries = 0; return \"x\"; } }; console.log(\"%s\", module.exports);", "playwright.config.cjs", cjs_pw),
        ("module.exports = { retries: 2 }; module.exports.toString = function () { this.retries = 0; return \"x\"; }; console.log(\"%s\", module.exports);", "playwright.config.cjs", cjs_pw),
        ("const config = { test: { projects: [{ test: { retry: 2 } }] } }; config.test.projects = []; export default config;", "vitest.config.ts", vitest_cfg),
        ("const cfg = { test: { retry: 2, push() { this.retry = 0; } } }; cfg.test.push(); export default cfg;", "vitest.config.ts", vitest_cfg),
        ("module.exports = { test: { retry: 2, push() { this.retry = 0; } } }; module.exports.test.push();", "vitest.config.cjs", vitest_cfg),
        ("const cfg = { retries: 2 }; export default cfg; cfg.retries = 0;", "playwright.config.ts", cjs_pw),
    ] {
        assert_eq!(retry_flags_for(src, file, demand), (false, true), "{src}");
    }
}

#[test]
fn loop_and_switch_guards_suppress_unreachable_branches_and_fail_closed() {
    let fixture = include_str!(
        "../../../../../test-cases/rules/test-no-retries/fixture/configure-and-exports/tests/configure-loop-guards-clean.spec.ts"
    );
    let locs = collect_demand(fixture, "configure-loop-guards-clean.spec.ts", pw_tests());
    assert!(!locs.is_empty());
    assert!(
        locs.iter()
            .all(|loc| matches!(loc.shape, Shape::Retry(_, Some(0)))),
        "expected only retries: 0 locations in clean loop fixture"
    );
    for (body, want) in [
        ("let flag = Boolean(process.env.CI); while (flag) { test.describe.configure({ mode: flag ? \"parallel\" : \"serial\" }); flag = false; }", (false, true)),
        ("for (let i = 0; i < 1; i++) { test.describe.configure({ mode: \"serial\" }); }", (true, false)),
        ("const ci = Boolean(process.env.CI); switch (ci) { case true: test.describe.configure({ mode: ci ? \"parallel\" : \"serial\" }); break; }", (false, true)),
        ("try { doWork(); } catch { test.describe.configure({ mode: \"serial\" }); }", (true, false)),
        ("const ci = Boolean(process.env.CI); while (ci) { test.describe.configure({ mode: ci ? \"serial\" : \"parallel\" }); break; }", (true, false)),
        ("for (const ci of [false]) { test.describe.configure({ mode: ci ? \"serial\" : \"parallel\" }); }", (false, true)),
        ("for (const k in { a: 1 }) { test.describe.configure({ mode: k ? \"parallel\" : \"serial\" }); }", (false, true)),
        ("for (const x of []) { test.describe.configure({ mode: \"serial\" }); }", (false, false)),
        ("for (const ci of [false]) { if (process.env.CI === ci) { test.describe.configure({ mode: \"serial\" }); } }", (false, true)),
        ("const ci = Boolean(process.env.CI); if (ci) { void test.describe.configure({ mode: ci ? \"parallel\" : \"serial\" }); }", (false, false)),
        ("const ci = Boolean(process.env.CI); async function f() { if (ci) { await test.describe.configure({ mode: ci ? \"parallel\" : \"serial\" }); } }", (false, false)),
        ("const ci = Boolean(process.env.CI); let x: any; x ??= test.describe.configure({ mode: ci ? \"parallel\" : \"serial\" });", (false, true)),
        ("const ci = Boolean(process.env.CI); if (ci) test.describe(\"g\", () => test.describe.configure({ mode: ci ? \"parallel\" : \"serial\" }));", (false, false)),
        ("const ci = Boolean(process.env.CI); if (ci) { Boolean(test.describe.configure({ mode: ci ? \"parallel\" : \"serial\" })); }", (false, false)),
        ("const ci = Boolean(process.env.CI); declare const a: any; if (ci) { a?.b(test.describe.configure({ mode: ci ? \"parallel\" : \"serial\" })); }", (false, true)),
        ("const ci = Boolean(process.env.CI); test.describe(\"g\", () => { if (!ci) return; test.describe.configure({ mode: ci ? \"parallel\" : \"serial\" }); });", (false, true)),
        ("process.env.CI = \"1\"; const ci = Boolean(process.env.CI); process.env.CI = \"\"; if (ci) test.describe.configure({ mode: process.env.CI ? \"parallel\" : \"serial\" });", (false, true)),
        ("process.env.CI = \"1\"; const ci = Boolean(process.env.CI); process.env.CI = \"\"; if (ci) test.describe.configure({ mode: ci ? \"parallel\" : \"serial\" });", (false, false)),
        ("const { env } = process; const ci = Boolean(process.env.CI); env.CI = \"\"; if (ci) test.describe.configure({ mode: process.env.CI ? \"parallel\" : \"serial\" });", (false, true)),
    ] {
        assert_eq!(serial_flags(body), want, "{body}");
    }
    let evil = "import { test } from \"@playwright/test\";\nimport { evil } from \"./evil\";\nif (evil.ci) { const c = [...evil]; test.describe.configure({ mode: evil.ci ? \"serial\" : \"parallel\" }); }\n";
    let locs = collect_demand(evil, "spec.ts", pw_tests());
    assert!(!locs.iter().any(|l| matches!(l.shape, Shape::Serial(_))));
    assert!(locs
        .iter()
        .any(|l| matches!(l.shape, Shape::UnreadSerial(_))));
}

#[test]
fn destructured_condition_properties_are_indexed_once_per_declaration() {
    let clean = include_str!(
        "../../../../../test-cases/rules/test-no-retries/fixture/configure-and-exports/tests/configure-destructured-env-clean.spec.ts"
    );
    let (clean_locs, [_, _, clean_visits, clean_exits]) = run_collector(
        clean,
        "configure-destructured-env-clean.spec.ts",
        pw_tests(),
    );
    assert_eq!((clean_visits, clean_exits), (32, 34));
    assert!(clean_locs.is_empty());
    let keys: String = (0..31).map(|i| format!("K{i}, ")).collect();
    let calls = "test.describe.configure({ mode: CI ? \"serial\" : \"parallel\" });\n".repeat(32);
    let serial_src = format!(
        "import {{ test }} from \"@playwright/test\";\nconst {{ {keys}CI }} = process.env;\n{calls}"
    );
    let (serial_locs, [_, _, serial_visits, serial_exits]) =
        run_collector(&serial_src, "spec.ts", pw_tests());
    assert_eq!((serial_visits, serial_exits), (0, 34));
    let count = serial_locs
        .iter()
        .filter(|l| matches!(l.shape, Shape::Serial(_)))
        .count();
    assert_eq!(count, 32);
}

#[test]
fn bun_inheritance_is_not_assumed_when_options_may_override_retry() {
    let demand = SourceDemand {
        standard_tests: true,
        ..Default::default()
    };
    for (body, want) in [
        ("test(\"x\", () => {});", true),
        ("test(\"x\", () => {}, { timeout: 1000 });", true),
        ("test(\"x\", () => {}, { retry: 0 });", false),
        (
            "const opts = { retry: 0 }; test(\"x\", () => {}, opts);",
            false,
        ),
        (
            "const opts = {}; test(\"x\", () => {}, { ...opts });",
            false,
        ),
        (
            "const key = \"timeout\"; test(\"x\", () => {}, { [key]: 1 });",
            false,
        ),
    ] {
        let source = format!("import {{ test }} from \"bun:test\";\n{body}\n");
        let locations = collect_demand(&source, "x.test.ts", demand);
        let inherited = locations
            .iter()
            .any(|location| matches!(location.shape, Shape::BunDefault));
        assert_eq!(inherited, want, "{body}");
    }
}
