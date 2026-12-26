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

#[test]
fn commonjs_export_alias_mutations_do_not_report_stale_retries() {
    let pw = SourceDemand {
        playwright_tests: true,
        ..Default::default()
    };
    let vt_cfg = SourceDemand {
        vitest_config: true,
        ..Default::default()
    };
    let flags = |src: &str, path: &str, demand: SourceDemand| {
        let locs = collect_demand(src, path, demand);
        (
            locs.iter()
                .any(|l| matches!(l.shape, Shape::Retry(_, Some(2)))),
            locs.iter()
                .any(|l| matches!(l.shape, Shape::UnreadRetry(..))),
        )
    };
    let cases = [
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
    ];
    for (src, path, demand, want) in cases {
        assert_eq!(flags(src, path, demand), want, "{src}");
    }
}

#[test]
fn unproven_member_calls_and_commonjs_escapes_do_not_report_stale_retries() {
    let pw = SourceDemand {
        playwright_tests: true,
        ..Default::default()
    };
    let cjs_pw = SourceDemand {
        playwright_config: true,
        ..Default::default()
    };
    let flags = |src: &str, path: &str, demand: SourceDemand| {
        let locs = collect_demand(src, path, demand);
        (
            locs.iter()
                .any(|l| matches!(l.shape, Shape::Retry(_, Some(2)))),
            locs.iter()
                .any(|l| matches!(l.shape, Shape::UnreadRetry(..))),
        )
    };
    let cases = [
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
        ("module.exports = { retries: 2 }; const alias = module.exports; console.log(alias.retries);", "playwright.config.cjs", cjs_pw, (true, false)),
        ("module.exports = { retries: 2 }; if (module.exports) console.log(module.exports.retries);", "playwright.config.cjs", cjs_pw, (true, false)),
    ];
    for (src, path, demand, want) in cases {
        assert_eq!(flags(src, path, demand), want, "{src}");
    }
}

#[test]
fn serialization_shadowed_guards_and_uninitialized_locals() {
    let pw = SourceDemand {
        playwright_tests: true,
        ..Default::default()
    };
    let retry_flags = |body: &str| {
        let src = format!("import {{ test }} from \"@playwright/test\";\n{body}\n");
        let locs = collect_demand(&src, "spec.ts", pw);
        (
            locs.iter()
                .any(|l| matches!(l.shape, Shape::Retry(_, Some(2)))),
            locs.iter()
                .any(|l| matches!(l.shape, Shape::UnreadRetry(..))),
        )
    };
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
        assert_eq!(retry_flags(body), want, "{body}");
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
    let mut source = String::from("const opts = { retries: 0 };\n");
    for _ in 0..100 {
        source.push_str("module.exports = opts;\n");
    }
    let path = Path::new("playwright.config.cjs");
    let allocator = Allocator::default();
    let source_type = no_mistakes_ts_facts::ast::source_type(path).expect("source type");
    let parsed = no_mistakes_ts_facts::ast::parse(path, &allocator, &source, source_type);
    let built = oxc_semantic::SemanticBuilder::new()
        .with_build_nodes(true)
        .build(&parsed.program);
    let demand = SourceDemand {
        playwright_config: true,
        ..Default::default()
    };
    let mut collector = super::Collector {
        bindings: super::bindings::Bindings::new(&parsed.program, &built.semantic, false, true),
        demand,
        line_starts: std::iter::once(0)
            .chain(source.match_indices('\n').map(|(offset, _)| offset + 1))
            .collect(),
        locations: Vec::new(),
        read_constants: super::configs::ReadConstants::default(),
    };
    collector.collect_config(&parsed.program, demand);
    assert_eq!(collector.read_constants.export_ref_scans.get(), 100);
    assert!(collector
        .locations
        .iter()
        .all(|loc| matches!(loc.shape, Shape::Retry("Playwright retries", Some(0)))));
}
