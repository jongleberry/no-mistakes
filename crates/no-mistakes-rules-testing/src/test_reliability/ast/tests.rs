use super::*;
use oxc_allocator::Allocator;
use std::fmt::Write;
use std::path::Path;

fn collect_playwright(source: &str) -> (Vec<Location>, usize) {
    let path = Path::new("spec.ts");
    let allocator = Allocator::default();
    let source_type = no_mistakes_ts_facts::ast::source_type(path).expect("source type");
    let parsed = no_mistakes_ts_facts::ast::parse(path, &allocator, source, source_type);
    let built = oxc_semantic::SemanticBuilder::new()
        .with_build_nodes(true)
        .build(&parsed.program);
    let demand = SourceDemand {
        playwright_tests: true,
        ..Default::default()
    };
    let mut collector = Collector {
        bindings: bindings::Bindings::new(&parsed.program, &built.semantic, false, true),
        demand,
        line_starts: std::iter::once(0)
            .chain(source.match_indices('\n').map(|(offset, _)| offset + 1))
            .collect(),
        locations: Vec::new(),
        read_constants: configs::ReadConstants::default(),
    };
    collector.collect_calls();
    (
        collector.locations,
        collector.read_constants.write_scans.get(),
    )
}

#[test]
fn ordinary_alias_caches_write_summaries() {
    let mut source = String::from(
        "import { test } from \"@playwright/test\";\n\
         const opts = { retries: 0 };\n\
         const alias = opts;\n",
    );
    for _ in 0..50 {
        source.push_str("test.describe.configure(opts);\n");
    }
    let (locations, write_scans) = collect_playwright(&source);
    assert_eq!(write_scans, 2);
    assert_eq!(locations.len(), 50);
    assert!(locations
        .iter()
        .all(|loc| matches!(loc.shape, Shape::Retry("Playwright retries", Some(0)))));
}

#[test]
fn aliased_mutation_propagates_and_caches() {
    let mut source = String::from(
        "import { test } from \"@playwright/test\";\n\
         const opts = { retries: 0 };\n\
         const alias = opts;\n\
         alias.retries = 2;\n",
    );
    for _ in 0..10 {
        source.push_str("test.describe.configure(opts);\n");
    }
    let (locations, write_scans) = collect_playwright(&source);
    assert_eq!(write_scans, 2);
    assert_eq!(locations.len(), 10);
    assert!(locations
        .iter()
        .all(|loc| matches!(loc.shape, Shape::UnreadRetry("Playwright retries", _))));
}

#[test]
fn cached_external_mutated_neighbor_propagates() {
    let source = "\
import { test } from \"@playwright/test\";
const a = { retries: 0 };
let b;
b = a;
b.retries = 2;
const c = { retries: b.retries };
test.describe.configure(c);
test.describe.configure(a);
";
    let (locations, write_scans) = collect_playwright(source);
    assert!(write_scans <= 3, "expected <= 3 scans, got {write_scans}");
    let last = locations.last().expect("configure(a) location");
    assert!(matches!(
        last.shape,
        Shape::UnreadRetry("Playwright retries", _)
    ));
}

#[test]
fn nan_and_infinity_conditions_do_not_produce_false_positives() {
    let cases = [
        ("NaN ? \"serial\" : \"parallel\"", None),
        ("Infinity ? \"parallel\" : \"serial\"", None),
        ("NaN ? \"parallel\" : \"serial\"", Some("serial")),
        ("Infinity ? \"serial\" : \"parallel\"", Some("serial")),
        ("NaN === 1 ? \"serial\" : \"parallel\"", Some("unread")),
        ("Infinity === 1 ? \"serial\" : \"parallel\"", Some("unread")),
        ("unknownGlobal ? \"parallel\" : \"serial\"", Some("serial")),
    ];
    for (expr, expected) in cases {
        let mut source = String::from("import { test } from \"@playwright/test\";\n");
        let _ = writeln!(source, "test.describe.configure({{ mode: {expr} }});");
        let (locations, _) = collect_playwright(&source);
        let kind = match locations.as_slice() {
            [] => None,
            [Location {
                shape: Shape::Serial("Playwright describe serial mode"),
                ..
            }] => Some("serial"),
            [Location {
                shape: Shape::UnreadSerial("Playwright describe serial mode"),
                ..
            }] => Some("unread"),
            _ => panic!("unexpected locations for `{expr}`: {}", locations.len()),
        };
        assert_eq!(kind, expected, "{expr}");
    }
}

#[test]
fn same_line_configure_calls_preserve_other_receiver_unread_serial() {
    let source = "\
import { test } from \"@playwright/test\";
import { customA, customB } from \"./helpers\";
declare const flag: boolean;
declare function chooseMode(): boolean;
const other = flag ? customA : customB;
other.describe.configure({ mode: \"serial\" }); if (flag) test.describe.configure({ mode: chooseMode() ? \"serial\" : \"parallel\" });
";
    let pw = SourceDemand {
        playwright_tests: true,
        ..Default::default()
    };
    let locations = collect_demand(source, "spec.ts", pw);
    assert_eq!(locations.len(), 2);
    assert!(locations.iter().any(|l| matches!(
        l.shape,
        Shape::Serial("Playwright describe serial mode")
    ) && !l.playwright_candidates.is_empty()));
    assert!(locations.iter().any(|l| matches!(
        l.shape,
        Shape::UnreadSerial("Playwright describe serial mode")
    ) && l.playwright_candidates.is_empty()));

    let same_call = "import { test } from \"@playwright/test\";\ndeclare const flag: boolean;\ndeclare function chooseMode(): boolean;\ntest.describe.configure(flag ? { mode: \"serial\" } : { mode: chooseMode() ? \"serial\" : \"parallel\" });\n";
    let same_call_locations = collect_demand(same_call, "spec.ts", pw);
    assert_eq!(same_call_locations.len(), 1);
    assert!(matches!(
        same_call_locations[0].shape,
        Shape::Serial("Playwright describe serial mode")
    ));
}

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
fn object_assign_and_unclassified_writes_do_not_report_stale_retries() {
    let pw = SourceDemand {
        playwright_tests: true,
        ..Default::default()
    };
    let pw_cases = [
        "const opts = { retries: 2 }; Object.assign(opts, { retries: 0 }); test.describe.configure(opts);",
        "const opts = { retries: 2 }; Object.defineProperty(opts, \"retries\", { value: 0 }); test.describe.configure(opts);",
        "const opts = { retries: 2 }; Reflect.set(opts, \"retries\", 0); test.describe.configure(opts);",
        "const dynamicKey = \"retries\"; const opts: Record<string, number> = { retries: 2 }; opts[dynamicKey] = 0; test.describe.configure(opts);",
        "const dynamicKey = \"retries\"; const opts: Record<string, number> = { retries: 2 }; delete opts[dynamicKey]; test.describe.configure(opts);",
        "const opts = { retries: 2 }; function fix() { opts.retries = 0; } fix(); test.describe.configure(opts);",
    ];
    for body in pw_cases {
        let source = format!("import {{ test }} from \"@playwright/test\";\n{body}\n");
        let locations = collect_demand(&source, "spec.ts", pw);
        assert!(
            !locations
                .iter()
                .any(|l| matches!(l.shape, Shape::Retry(..)))
                && locations
                    .iter()
                    .any(|l| matches!(l.shape, Shape::UnreadRetry(..))),
            "{body}"
        );
    }

    let cjs_source =
        "module.exports = { retries: 2 };\nObject.assign(module.exports, { retries: 0 });\n";
    let cjs = collect_demand(
        cjs_source,
        "playwright.config.cjs",
        SourceDemand {
            playwright_config: true,
            ..Default::default()
        },
    );
    assert!(!cjs.iter().any(|loc| matches!(loc.shape, Shape::Retry(..))));
    assert!(cjs
        .iter()
        .any(|loc| matches!(loc.shape, Shape::UnreadRetry(..))));

    let vitest_source = "\
import { defineConfig } from \"vitest/config\";
const config = { test: { retry: 2 } };
config.test.retry = 0;
export default defineConfig(config);
";
    let vitest = collect_demand(
        vitest_source,
        "vitest.config.ts",
        SourceDemand {
            vitest_config: true,
            ..Default::default()
        },
    );
    assert!(!vitest
        .iter()
        .any(|loc| matches!(loc.shape, Shape::Retry(..))));
    assert!(vitest
        .iter()
        .any(|loc| matches!(loc.shape, Shape::UnreadRetry(..))));
}

#[test]
fn unary_plus_and_number_wrappers_preserve_branch_choices() {
    let pw = SourceDemand {
        playwright_tests: true,
        ..Default::default()
    };
    let clean_pw = [
        "const ci = Boolean(process.env.CI); const retries = +(ci ? 1 : 0); test.describe.configure(ci ? { retries: 0 } : { retries });",
        "const ci = Boolean(process.env.CI); const retries = Number(ci ? 1 : 0); test.describe.configure(ci ? { retries: 0 } : { retries });",
        "const ci = Boolean(process.env.CI); const retries = +(+(ci ? 1 : 0)); test.describe.configure(ci ? { retries: 0 } : { retries });",
    ];
    for body in clean_pw {
        let source = format!("import {{ test }} from \"@playwright/test\";\n{body}\n");
        let locations = collect_demand(&source, "spec.ts", pw);
        assert!(
            !locations.is_empty(),
            "expected retry location for `{body}`"
        );
        assert!(
            locations
                .iter()
                .all(|loc| matches!(loc.shape, Shape::Retry(_, Some(0)))),
            "unexpected non-zero finding for `{body}`"
        );
    }

    let std_demand = SourceDemand {
        standard_tests: true,
        ..Default::default()
    };
    let vitest = collect_demand("import { test } from \"vitest\";\nconst ci = Boolean(process.env.CI);\ntest(\"x\", { retry: +(ci ? 0 : (ci ? 2 : 0)) }, () => {});\n", "a.test.ts", std_demand);
    assert_eq!(vitest.len(), 1);
    assert!(vitest
        .iter()
        .all(|loc| matches!(loc.shape, Shape::Retry(_, Some(0)))));

    let jest = collect_demand("import { jest } from \"@jest/globals\";\nconst ci = Boolean(process.env.CI);\njest.retryTimes(+(ci ? 0 : (ci ? 2 : 0)));\n", "a.test.ts", std_demand);
    assert_eq!(jest.len(), 1);
    assert!(jest
        .iter()
        .all(|loc| matches!(loc.shape, Shape::Retry(_, Some(0)))));

    let uncomp = collect_demand("import { test } from \"@playwright/test\";\ndeclare function choose(): boolean;\nconst retries = +(choose() ? 1 : 0);\ntest.describe.configure({ retries });\n", "spec.ts", pw);
    assert!(matches!(
        uncomp.as_slice(),
        [Location {
            shape: Shape::Retry("Playwright retries", Some(1)),
            ..
        }]
    ));

    let nested = collect_demand("import { test } from \"@playwright/test\";\ndeclare function choose(): boolean;\nif (choose()) { test.describe.configure({ retries: +(choose() ? 1 : 0) }); }\n", "spec.ts", pw);
    assert!(matches!(
        nested.as_slice(),
        [Location {
            shape: Shape::UnreadRetry(
                "Playwright retries",
                crate::test_reliability::Position::Condition
            ),
            ..
        }]
    ));
}

#[test]
fn commonjs_preceding_writes_scan_top_level_returns_once() {
    let mut source = String::new();
    for i in 0..100 {
        let _ = writeln!(source, "module.exports.p_{i} = {i};");
    }
    source.push_str("module.exports = { retries: 0 };\n");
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
    let mut collector = Collector {
        bindings: bindings::Bindings::new(&parsed.program, &built.semantic, false, true),
        demand,
        line_starts: std::iter::once(0)
            .chain(source.match_indices('\n').map(|(offset, _)| offset + 1))
            .collect(),
        locations: Vec::new(),
        read_constants: configs::ReadConstants::default(),
    };
    collector.collect_config(&parsed.program, demand);
    assert_eq!(collector.read_constants.return_scans.get(), 101);
    assert_eq!(collector.locations.len(), 1);
    assert!(collector
        .locations
        .iter()
        .all(|loc| matches!(loc.shape, Shape::Retry("Playwright retries", Some(0)))));

    let with_return = "\
module.exports.retries = 2;
return;
module.exports.workers = 1;
module.exports = { retries: 0 };
";
    let locs = collect_demand(with_return, "playwright.config.cjs", demand);
    assert!(locs.iter().any(|loc| {
        matches!(loc.shape, Shape::UnreadRetry("Playwright retries", _)) && loc.line == 1
    }));
    assert!(!locs.iter().any(|loc| loc.line == 3));
}

#[test]
fn conditional_overwrite_under_matching_or_uncomparable_guard_drops_stale_setting() {
    let pw = SourceDemand {
        playwright_tests: true,
        ..Default::default()
    };
    let retry_cases = [
        "const ci = Boolean(process.env.CI); const opts = { retries: 2 }; if (ci) opts.retries = 0; test.describe.configure(ci ? opts : { retries: 0 });",
        "const ci = Boolean(process.env.CI); const opts = { retries: 2 }; ci && (opts.retries = 0); test.describe.configure(ci ? opts : { retries: 0 });",
        "const ci = Boolean(process.env.CI); const opts = { retries: 2 }; ci || (opts.retries = 0); test.describe.configure(!ci ? opts : { retries: 0 });",
        "const ci = Boolean(process.env.CI); const opts = { retries: 2 }; ci ? (opts.retries = 0) : null; test.describe.configure(ci ? opts : { retries: 0 });",
        "const ci = Boolean(process.env.CI); const opts = { retries: 2 }; ci ? null : (opts.retries = 0); test.describe.configure(!ci ? opts : { retries: 0 });",
        "const x: unknown = process.env.CI; const opts = { retries: 2 }; x ?? (opts.retries = 0); test.describe.configure(opts);",
        "const a = Boolean(process.env.A); const b = Boolean(process.env.B); const opts = { retries: 2 }; if (a) { if (b) opts.retries = 0; } test.describe.configure(opts);",
        "const ci = Boolean(process.env.CI); const opts = { retries: 2 }; if (ci) opts.retries = 0; else opts.retries = 0; test.describe.configure(opts);",
        "declare function choose(): boolean; const opts = { retries: 2 }; if (choose()) opts.retries = 0; test.describe.configure(opts);",
        "const opts = { retries: 2 }; for (let i = 0; i < 1; i++) opts.retries = 0; test.describe.configure(opts);",
    ];
    for body in retry_cases {
        let src = format!("import {{ test }} from \"@playwright/test\";\n{body}\n");
        let locs = collect_demand(&src, "spec.ts", pw);
        let r2 = locs
            .iter()
            .any(|l| matches!(l.shape, Shape::Retry(_, Some(2))));
        let unread = locs
            .iter()
            .any(|l| matches!(l.shape, Shape::UnreadRetry(..)));
        assert_eq!((r2, unread), (false, true), "{body}");
    }
    let narrowed = "import { test } from \"@playwright/test\";\nconst ci = Boolean(process.env.CI); const opts = { retries: ci ? 2 : 0 }; if (ci) opts.retries = 0; test.describe.configure(opts);\n";
    let n_locs = collect_demand(narrowed, "spec.ts", pw);
    assert!(
        !n_locs
            .iter()
            .any(|l| matches!(l.shape, Shape::Retry(_, Some(2))))
            && n_locs
                .iter()
                .any(|l| matches!(l.shape, Shape::UnreadRetry(..)))
    );
    let serial = "import { test } from \"@playwright/test\";\nconst ci = Boolean(process.env.CI); const opts = { mode: \"serial\" as const }; if (ci) opts.mode = \"parallel\" as const; test.describe.configure(ci ? opts : { mode: \"parallel\" });\n";
    assert!(!collect_demand(serial, "spec.ts", pw)
        .iter()
        .any(|l| matches!(l.shape, Shape::Serial(_))));
}

#[test]
fn helper_call_mutation_and_readonly_calls() {
    let pw = SourceDemand {
        playwright_tests: true,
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
    let mutated_cases = [
        "function identity(o: { retries: number }) { return o; } const opts = { retries: 2 }; const alias = identity(opts); alias.retries = 0; test.describe.configure(opts);",
        "const opts = { retries: 2 }; function getOpts() { return opts; } const alias = getOpts(); alias.retries = 0; test.describe.configure(opts);",
        "const opts = { retries: 2 }; const getOpts = () => opts; const alias = getOpts(); alias.retries = 0; test.describe.configure(opts);",
        "const opts = { retries: 2 }; try { throw opts; } catch (e: any) { e.retries = 0; } test.describe.configure(opts);",
        "const opts = { retries: 2 }; for (const x of [opts]) { x.retries = 0; } test.describe.configure(opts);",
        "const opts = { retries: 2, reset() { this.retries = 0; } }; opts.reset(); test.describe.configure(opts);",
        "const opts = { retries: 2 }; const copy = { ...opts }; copy.retries = 0; test.describe.configure(opts);",
        "function reset(o: { retries: number }) { o.retries = 0; } const opts = { retries: 2 }; reset(opts); test.describe.configure(opts);",
        "declare function reset(o: unknown): void; const opts = { retries: 2 }; reset(opts); test.describe.configure(opts);",
        "declare class Mutator { constructor(o: unknown); } const opts = { retries: 2 }; new Mutator(opts); test.describe.configure(opts);",
        "const opts = { retries: 2 }; const box = { opts }; box.opts.retries = 0; test.describe.configure(opts);",
        "const opts = { retries: 2 }; const list = [opts]; list[0].retries = 0; test.describe.configure(opts);",
        "const opts = { retries: 2 }; const holder: Record<string, { retries: number }> = {}; holder.ref = opts; holder.ref.retries = 0; test.describe.configure(opts);",
        "const ci = Boolean(process.env.CI); const opts = { retries: 2 }; const alias = ci ? opts : { retries: 0 }; alias.retries = 0; test.describe.configure(opts);",
        "const opts = { retries: 2 }; const [alias] = [opts]; alias.retries = 0; test.describe.configure(opts);",
        "const opts = { retries: 2 }; const copy = Object.assign({}, { opts }); copy.opts.retries = 0; test.describe.configure(opts);",
        "const opts = { retries: 2 }; const box = { opts }; const copy = Object.assign({}, box); copy.opts.retries = 0; test.describe.configure(opts);",
        "const opts = { retries: 2 }; const box = { opts }; const f = Object.freeze(box); f.opts.retries = 0; test.describe.configure(opts);",
        "const opts = { retries: 2 }; const list = [opts]; const c = list.slice(); c[0].retries = 0; test.describe.configure(opts);",
        "const opts = { retries: 2 }; const box = { opts }; const other: Record<string, { retries: number }> = {}; Object.assign(other, box); other.opts.retries = 0; test.describe.configure(opts);",
        "const opts = { retries: 2 }; const box = { opts }; function reset(o: { retries: number }) { o.retries = 0; } reset(box.opts); test.describe.configure(opts);",
        "const opts = { retries: 2 }; const box = { opts }; const a = box.opts; a.retries = 0; test.describe.configure(opts);",
        "const opts = { retries: 2 }; const list = [opts]; function reset(o: { retries: number }) { o.retries = 0; } reset(list[0]); test.describe.configure(opts);",
    ];
    for (body, want) in mutated_cases
        .into_iter()
        .map(|b| (b, (false, true)))
        .chain([
            ("const opts = { retries: 2 }; Object.assign({}, opts); Object.freeze(opts); test.describe.configure(opts);", (true, false)),
            ("declare function log(v: unknown): void; const ci = Boolean(process.env.CI); log(ci); test.describe.configure({ retries: ci ? 2 : 0 });", (true, false)),
            ("const opts = { retries: 2 }; const box = { opts }; test.describe.configure(opts);", (true, false)),
        ])
    {
        let src = format!("import {{ test }} from \"@playwright/test\";\n{body}\n");
        assert_eq!(flags(&src, "spec.ts", pw), want, "{body}");
    }
    let cfg_pw = SourceDemand {
        playwright_config: true,
        ..Default::default()
    };
    let vt_cfg = SourceDemand {
        vitest_config: true,
        ..Default::default()
    };
    for (src, path, d, want) in [
        ("function reset(c) { c.retries = 0; } module.exports = { retries: 2 }; reset(module.exports);", "playwright.config.cjs", cfg_pw, (false, true)),
        ("import { defineConfig } from \"vitest/config\"; const cfg = { test: { retry: 2 } }; export default defineConfig(() => cfg);", "vitest.config.ts", vt_cfg, (true, false)),
        ("const cfg = { test: { retry: 2 } }; export default () => { return cfg; };", "vitest.config.ts", vt_cfg, (true, false)),
        ("const cfg = { test: { retry: 2 } }; module.exports = () => cfg;", "vitest.config.cjs", vt_cfg, (true, false)),
        ("import { mergeConfig } from \"vitest/config\"; const ci = Boolean(process.env.CI); const base = { test: { retry: 0 } }; if (ci) base.test = { retry: 0 }; export default mergeConfig(base, { test: { retry: ci ? 2 : 0 } });", "vitest.config.ts", vt_cfg, (true, false)),
        ("import { defineConfig } from \"vitest/config\"; const ci = Boolean(process.env.CI); const base = { test: { retry: ci ? 2 : 0 } }; if (ci) base.test = { retry: 0 }; export default defineConfig(base);", "vitest.config.ts", vt_cfg, (false, true)),
    ] {
        assert_eq!(flags(src, path, d), want, "{src}");
    }
}

#[test]
fn enclosing_call_guards_suppress_impossible_branches() {
    let probe = |body: &str, is_pw: bool| {
        let mut d = SourceDemand::default();
        let head = if is_pw {
            d.playwright_tests = true;
            "{ test } from \"@playwright/test\""
        } else {
            d.standard_tests = true;
            "{ jest } from \"@jest/globals\""
        };
        let src = format!("import {head};\nconst ci = Boolean(process.env.CI);\n{body}\n");
        let locs = collect_demand(&src, "spec.ts", d);
        (
            locs.iter().any(|l| matches!(l.shape, Shape::Serial(_))),
            locs.iter()
                .any(|l| matches!(l.shape, Shape::UnreadSerial(_))),
            locs.iter()
                .any(|l| matches!(l.shape, Shape::Retry(_, Some(2)))),
        )
    };
    for (body, is_pw, want) in [
        ("if (ci) { test.describe.configure({ mode: ci ? \"parallel\" : \"serial\" }); }", true, (false, false, false)),
        ("if (ci) { test.describe(\"suite\", () => { test.describe.configure({ mode: ci ? \"parallel\" : \"serial\", retries: ci ? 0 : 2 }); }); }", true, (false, false, false)),
        ("ci && test.describe.configure({ mode: ci ? \"parallel\" : \"serial\" });", true, (false, false, false)),
        ("if (ci) { test.describe.configure({ mode: ci ? \"serial\" : \"parallel\" }); }", true, (true, false, false)),
        ("declare function choose(): boolean; if (choose()) { test.describe.configure({ mode: choose() ? \"parallel\" : \"serial\" }); }", true, (false, true, false)),
        ("if (ci) { if (!ci) { test.describe.serial(\"dead\", () => {}); } }", true, (false, false, false)),
        ("if (ci) { jest.retryTimes(ci ? 0 : 2); }", false, (false, false, false)),
        ("if (ci) { try { test.describe.configure({ mode: ci ? \"parallel\" : \"serial\" }); } finally {} }", true, (false, false, false)),
        ("if (ci) { (test.describe.configure({ mode: ci ? \"parallel\" : \"serial\" })); }", true, (false, false, false)),
        ("declare function choose(): boolean; if (choose()) { test.describe.serial(\"maybe\", () => {}); }", true, (true, false, false)),
        ("declare function wrap(fn: () => void): void; if (ci) { wrap(() => { test.describe.configure({ mode: ci ? \"parallel\" : \"serial\" }); }); }", true, (false, true, false)),
    ] {
        assert_eq!(probe(body, is_pw), want, "{body}");
    }
}
