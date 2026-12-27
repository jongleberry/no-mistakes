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

fn cfg(playwright_tests: bool, playwright_config: bool, vitest_config: bool) -> SourceDemand {
    SourceDemand {
        playwright_tests,
        playwright_config,
        vitest_config,
        ..Default::default()
    }
}

fn check_cases(cases: &[(&str, &str, SourceDemand, (bool, bool))]) {
    for &(src, path, demand, want) in cases {
        assert_eq!(retry_flags(src, path, demand), want, "{src}");
    }
}

fn retry_flags(src: &str, path: &str, demand: SourceDemand) -> (bool, bool) {
    let locs = collect_demand(src, path, demand);
    let r = locs
        .iter()
        .any(|l| matches!(l.shape, Shape::Retry(_, Some(2))));
    let u = locs
        .iter()
        .any(|l| matches!(l.shape, Shape::UnreadRetry(..)));
    (r, u)
}

fn collect_with_stats(src: &str, file: &str, demand: SourceDemand) -> (Vec<Location>, [usize; 3]) {
    let path = Path::new(file);
    let alloc = Allocator::default();
    let st = no_mistakes_ts_facts::ast::source_type(path).expect("source type");
    let parsed = no_mistakes_ts_facts::ast::parse(path, &alloc, src, st);
    let built = oxc_semantic::SemanticBuilder::new()
        .with_build_nodes(true)
        .build(&parsed.program);
    let pw = demand.playwright_tests || demand.vitest_config || demand.playwright_config;
    let ls = std::iter::once(0)
        .chain(src.match_indices('\n').map(|(o, _)| o + 1))
        .collect();
    let mut c = super::Collector {
        bindings: super::bindings::Bindings::new(&parsed.program, &built.semantic, false, pw),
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
    let rc = &c.read_constants;
    let s = [
        rc.export_ref_scans.get(),
        rc.write_scans.get(),
        rc.write_effects_applied.get(),
    ];
    (c.locations, s)
}

#[test]
fn commonjs_export_alias_mutations_do_not_report_stale_retries() {
    let (pw, vt_cfg) = (cfg(true, false, false), cfg(false, false, true));
    check_cases(&[
        ("import { test } from \"@playwright/test\"; const opts = { retries: 2 }; module.exports = opts; module.exports.retries = 0; test.describe.configure(opts);", "spec.ts", pw, (false, true)),
        ("import { test } from \"@playwright/test\"; const opts = { retries: 2 }; exports = opts; exports.retries = 0; test.describe.configure(opts);", "spec.ts", pw, (false, true)),
        ("import { test } from \"@playwright/test\"; const opts = { retries: 2 }; exports.opts = opts; exports.opts.retries = 0; test.describe.configure(opts);", "spec.ts", pw, (false, true)),
        ("import { test } from \"@playwright/test\"; const opts = { retries: 2 }; module.exports = opts; const a = module.exports; a.retries = 0; test.describe.configure(opts);", "spec.ts", pw, (false, true)),
        ("import { test } from \"@playwright/test\"; const opts = { retries: 2 }; module.exports = opts; Object.assign(module.exports, { retries: 0 }); test.describe.configure(opts);", "spec.ts", pw, (false, true)),
        ("import { test } from \"@playwright/test\"; const opts = { retries: 2 }; module.exports = { opts }; module.exports.opts.retries = 0; test.describe.configure(opts);", "spec.ts", pw, (false, true)),
        ("import { test } from \"@playwright/test\"; const opts = { retries: 2 }; (module.exports = opts).retries = 0; test.describe.configure(opts);", "spec.ts", pw, (false, true)),
        ("import { test } from \"@playwright/test\"; const opts = { retries: 2 }; let alias: any; (alias = opts).retries = 0; test.describe.configure(opts);", "spec.ts", pw, (false, true)),
        ("const cfg = { test: { retry: 2 } }; module.exports = () => cfg; module.exports().test.retry = 0;", "vitest.config.cjs", vt_cfg, (false, true)),
        ("import { test } from \"@playwright/test\"; const opts = { retries: 2 }; module.exports = opts; test.describe.configure(opts);", "spec.ts", pw, (true, false)),
        ("import { test } from \"@playwright/test\"; const opts = { retries: 2 }; module[\"exports\"] = opts; test.describe.configure(opts);", "spec.ts", pw, (true, false)),
        ("import { test } from \"@playwright/test\"; const opts = { retries: 2 }; exports = opts; test.describe.configure(opts);", "spec.ts", pw, (true, false)),
        ("const cfg = { test: { retry: 2 } }; module.exports = () => cfg;", "vitest.config.cjs", vt_cfg, (true, false)),
    ]);
}

#[test]
fn unproven_member_calls_and_commonjs_escapes_do_not_report_stale_retries() {
    let (pw, cjs_pw) = (cfg(true, false, false), cfg(false, true, false));
    check_cases(&[
        ("import { test } from \"@playwright/test\"; const opts = { retries: 2, includes() { this.retries = 0; } }; opts.includes(); test.describe.configure(opts);", "spec.ts", pw, (false, true)),
        ("import { test } from \"@playwright/test\"; const opts = { retries: 2, push() { this.retries = 0; } }; opts.push(); test.describe.configure(opts);", "spec.ts", pw, (false, true)),
        ("import { test } from \"@playwright/test\"; const opts = { retries: 2, hasOwnProperty() { this.retries = 0; } }; opts.hasOwnProperty(); test.describe.configure(opts);", "spec.ts", pw, (false, true)),
        ("module.exports = { retries: 2 }; let alias; alias = module.exports; alias.retries = 0;", "playwright.config.cjs", cjs_pw, (false, true)),
        ("module.exports = { retries: 2 }; let alias; (alias = module.exports).retries = 0;", "playwright.config.cjs", cjs_pw, (false, true)),
        ("(module.exports = { retries: 2 }).retries = 0;", "playwright.config.cjs", cjs_pw, (false, true)),
        ("module.exports = { retries: 2 }; function get() { return module.exports; } get().retries = 0;", "playwright.config.cjs", cjs_pw, (false, true)),
        ("module.exports = { retries: 2 }; const get = () => module.exports; get().retries = 0;", "playwright.config.cjs", cjs_pw, (false, true)),
        ("module.exports = { retries: 2 }; try { throw module.exports; } catch (e) { e.retries = 0; }", "playwright.config.cjs", cjs_pw, (false, true)),
        ("module.exports = { retries: 2 }; for (const x of [module.exports]) { x.retries = 0; }", "playwright.config.cjs", cjs_pw, (false, true)),
        ("module.exports = { retries: 2, includes() { this.retries = 0; } }; module.exports.includes();", "playwright.config.cjs", cjs_pw, (false, true)),
        ("module.exports = { retries: 2, push() { this.retries = 0; } }; module.exports.push();", "playwright.config.cjs", cjs_pw, (false, true)),
        ("module.exports = { retries: 2 }; const m = module; m.exports.retries = 0;", "playwright.config.cjs", cjs_pw, (false, true)),
        ("module.exports = { retries: 2 }; const alias = module.exports; Boolean(alias.retries);", "playwright.config.cjs", cjs_pw, (true, false)),
        ("module.exports = { retries: 2 }; if (module.exports) console.log(module.exports.retries);", "playwright.config.cjs", cjs_pw, (true, false)),
    ]);
}

#[test]
fn serialization_shadowed_guards_and_uninitialized_locals() {
    let pw = cfg(true, false, false);
    let serial_flags = |body: &str| {
        let src = format!("import {{ test }} from \"@playwright/test\";\n{body}\n");
        let locs = collect_demand(&src, "spec.ts", pw);
        (
            locs.iter().any(|l| matches!(l.shape, Shape::Serial(_))),
            locs.iter()
                .any(|l| matches!(l.shape, Shape::UnreadSerial(_))),
        )
    };
    for (body, want) in [
        ("const opts = { retries: 2, toJSON() { this.retries = 0; return {}; } }; JSON.stringify(opts); test.describe.configure(opts);", (false, true)),
        ("const opts = { retries: 2, toString() { this.retries = 0; return \"\"; } }; String(opts); test.describe.configure(opts);", (false, true)),
        ("const opts = { retries: 2, valueOf() { this.retries = 0; return 0; } }; Number(opts); test.describe.configure(opts);", (false, true)),
        ("const opts = { retries: 2 }; Boolean(opts); test.describe.configure(opts);", (true, false)),
        ("const ci = Boolean(process.env.CI); if (ci) { const ci = !Boolean(process.env.CI); test.describe.configure(ci ? { retries: 0 } : { retries: 2 }); }", (true, false)),
        ("const ci = Boolean(process.env.CI); if (ci) { const ci = !Boolean(process.env.CI); test.describe.configure(ci ? { retries: 2 } : { retries: 0 }); }", (false, false)),
        ("const opts = { retries: 2, valueOf() { this.retries = 0; return 0; } }; opts == 0; test.describe.configure(opts);", (false, true)),
        ("const opts = { retries: 2, valueOf() { this.retries = 0; return 0; } }; opts != 0; test.describe.configure(opts);", (false, true)),
        ("const opts = { retries: 2, toString() { this.retries = 0; return \"k\"; } }; opts in {}; test.describe.configure(opts);", (false, true)),
        ("const opts = { retries: 2, [Symbol.hasInstance]() { this.retries = 0; return false; } }; ({}) instanceof opts; test.describe.configure(opts);", (false, true)),
        ("const opts = { retries: 2, toString() { this.retries = 0; return \"k\"; } }; Object.hasOwn({}, opts); test.describe.configure(opts);", (false, true)),
        ("const opts = { retries: 2 }; \"retries\" in opts; opts === null; test.describe.configure(opts);", (true, false)),
        ("const opts = { retries: 2, get reset() { this.retries = 0; return true; } }; opts.reset; test.describe.configure(opts);", (false, true)),
        ("const opts = { retries: 2, get reset() { this.retries = 0; return true; } }; if (opts.reset) {} test.describe.configure(opts);", (false, true)),
        ("const opts = { retries: 2, get reset() { this.retries = 0; return true; } }; test.describe.configure({ ...opts });", (false, true)),
        ("const proto = { get reset() { return true; } }; const opts = { retries: 2, __proto__: proto }; opts.reset; test.describe.configure(opts);", (false, true)),
        ("const opts = { retries: 2 }; opts; test.describe.configure(opts);", (true, false)),
    ] {
        let src = format!("import {{ test }} from \"@playwright/test\";\n{body}\n");
        assert_eq!(retry_flags(&src, "spec.ts", pw), want, "{body}");
    }
    for (body, want) in [
        ("const ci = Boolean(process.env.CI); if (ci) { const ci = Boolean(process.env.OTHER); test.describe.configure({ mode: ci ? (ci ? \"parallel\" : \"serial\") : \"parallel\" }); }", (false, false)),
        ("let ci; const mode = ci ? \"serial\" : \"parallel\"; test.describe.configure({ mode });", (false, false)),
        ("var ci; const mode = ci ? \"serial\" : \"parallel\"; test.describe.configure({ mode });", (false, false)),
        ("let ci; const mode = ci === undefined ? \"parallel\" : \"serial\"; test.describe.configure({ mode });", (false, false)),
        ("let ci; const mode = ci ? \"parallel\" : \"serial\"; test.describe.configure({ mode });", (true, false)),
        ("declare const ci: boolean; const mode = ci ? \"serial\" : \"parallel\"; test.describe.configure({ mode });", (true, false)),
        ("function enabled() {} const mode = enabled ? \"parallel\" : \"serial\"; test.describe.configure({ mode });", (false, false)),
        ("function enabled() {} const mode = enabled ? \"serial\" : \"parallel\"; test.describe.configure({ mode });", (true, false)),
        ("class Enabled {} const mode = Enabled ? \"parallel\" : \"serial\"; test.describe.configure({ mode });", (false, false)),
        ("const enabled = () => {}; const mode = enabled ? \"parallel\" : \"serial\"; test.describe.configure({ mode });", (false, false)),
        ("enum Mode { A } const mode = Mode ? \"parallel\" : \"serial\"; test.describe.configure({ mode });", (false, true)),
    ] {
        assert_eq!(serial_flags(body), want, "{body}");
    }
}

#[test]
fn commonjs_export_escape_classification_is_cached_once_per_file() {
    let src = format!(
        "const opts = {{ retries: 0 }};\n{}",
        "module.exports = opts;\n".repeat(100)
    );
    let (locs, [export_scans, _, _]) =
        collect_with_stats(&src, "playwright.config.cjs", cfg(false, true, false));
    assert_eq!(export_scans, 100);
    assert_eq!(locs.len(), 1);
    assert!(locs
        .iter()
        .all(|l| matches!(l.shape, Shape::Retry("Playwright retries", Some(0)))));
}

#[test]
fn unrelated_property_writes_do_not_cause_quadratic_configure_processing() {
    let writes: String = (0..100)
        .map(|i| format!("opts.extra_{i} = {i};\n"))
        .collect();
    let calls = "test.describe.configure(opts);\n".repeat(100);
    let src = format!("import {{ test }} from \"@playwright/test\";\nconst opts = {{ retries: 0 }};\n{writes}{calls}");
    let (locs, [_, write_scans, effects]) =
        collect_with_stats(&src, "spec.ts", cfg(true, false, false));
    assert_eq!((write_scans, effects), (1, 0));
    assert_eq!(
        locs.iter()
            .filter(|l| matches!(l.shape, Shape::Retry("Playwright retries", Some(0))))
            .count(),
        100
    );
}
