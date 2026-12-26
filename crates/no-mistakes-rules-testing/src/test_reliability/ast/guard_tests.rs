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

fn retry_flags(body: &str) -> (bool, bool) {
    let src = format!("import {{ test }} from \"@playwright/test\";\n{body}\n");
    let locs = collect_demand(&src, "spec.ts", pw_tests());
    let has_two = locs
        .iter()
        .any(|l| matches!(l.shape, Shape::Retry(_, Some(2))));
    let has_unread = locs
        .iter()
        .any(|l| matches!(l.shape, Shape::UnreadRetry(..)));
    (has_two, has_unread)
}

fn serial_flags(body: &str) -> (bool, bool) {
    let src = format!("import {{ test }} from \"@playwright/test\";\n{body}\n");
    let locs = collect_demand(&src, "spec.ts", pw_tests());
    let has_serial = locs.iter().any(|l| matches!(l.shape, Shape::Serial(_)));
    let has_unread = locs
        .iter()
        .any(|l| matches!(l.shape, Shape::UnreadSerial(_)));
    (has_serial, has_unread)
}

#[test]
fn primitive_member_properties_are_indexed_once_per_symbol() {
    let source = include_str!(
        "../../../../../test-cases/rules/test-no-retries/fixture/configure-and-exports/tests/configure-many-primitive-reads-clean.spec.ts"
    );
    let path = Path::new("configure-many-primitive-reads-clean.spec.ts");
    let allocator = Allocator::default();
    let source_type = no_mistakes_ts_facts::ast::source_type(path).expect("source type");
    let parsed = no_mistakes_ts_facts::ast::parse(path, &allocator, source, source_type);
    let built = oxc_semantic::SemanticBuilder::new()
        .with_build_nodes(true)
        .build(&parsed.program);
    let demand = pw_tests();
    let line_starts = std::iter::once(0)
        .chain(source.match_indices('\n').map(|(o, _)| o + 1))
        .collect();
    let mut collector = super::Collector {
        bindings: super::bindings::Bindings::new(&parsed.program, &built.semantic, false, true),
        demand,
        line_starts,
        locations: Vec::new(),
        read_constants: super::configs::ReadConstants::default(),
    };
    collector.collect_calls();
    assert_eq!(collector.read_constants.primitive_prop_visits.get(), 33);
    assert_eq!(collector.read_constants.write_scans.get(), 1);
    assert_eq!(collector.locations.len(), 1);
    assert!(matches!(
        collector.locations[0].shape,
        Shape::Retry("Playwright retries", Some(0))
    ));
    assert_eq!(
        retry_flags(
            "const opts = { retries: 2, key: 0, key: { x: 1 } }; mutate(opts.key); test.describe.configure(opts);"
        ),
        (false, true)
    );
    assert_eq!(
        retry_flags(
            "const opts = { retries: 2, key: { x: 1 }, key: 0 }; mutate(opts.key); test.describe.configure(opts);"
        ),
        (true, false)
    );
    assert_eq!(
        retry_flags(
            "const proto = { get reset() { return true; } }; const opts = { retries: 2, __proto__: proto }; opts.reset; test.describe.configure(opts);"
        ),
        (false, true)
    );
}

#[test]
fn loop_and_switch_guards_suppress_unreachable_branches_and_fail_closed() {
    let fixture = include_str!(
        "../../../../../test-cases/rules/test-no-retries/fixture/configure-and-exports/tests/configure-loop-guards-clean.spec.ts"
    );
    let locs = collect_demand(fixture, "configure-loop-guards-clean.spec.ts", pw_tests());
    assert!(
        locs.iter()
            .all(|loc| matches!(loc.shape, Shape::Retry(_, Some(0)))),
        "expected only retries: 0 locations in clean loop fixture"
    );
    for (body, want) in [
        (
            "let flag = Boolean(process.env.CI); while (flag) { test.describe.configure({ mode: flag ? \"parallel\" : \"serial\" }); flag = false; }",
            (false, true),
        ),
        (
            "for (let i = 0; i < 1; i++) { test.describe.configure({ mode: \"serial\" }); }",
            (false, true),
        ),
        (
            "const ci = Boolean(process.env.CI); switch (ci) { case true: test.describe.configure({ mode: ci ? \"parallel\" : \"serial\" }); break; }",
            (false, true),
        ),
        (
            "try { doWork(); } catch { test.describe.configure({ mode: \"serial\" }); }",
            (false, true),
        ),
        (
            "const ci = Boolean(process.env.CI); while (ci) { test.describe.configure({ mode: ci ? \"serial\" : \"parallel\" }); break; }",
            (true, false),
        ),
        (
            "for (const ci of [false]) { test.describe.configure({ mode: ci ? \"serial\" : \"parallel\" }); }",
            (false, true),
        ),
        (
            "for (const k in { a: 1 }) { test.describe.configure({ mode: k ? \"parallel\" : \"serial\" }); }",
            (false, true),
        ),
        (
            "for (const x of []) { test.describe.configure({ mode: \"serial\" }); }",
            (false, true),
        ),
        (
            "for (const ci of [false]) { if (process.env.CI === ci) { test.describe.configure({ mode: \"serial\" }); } }",
            (false, true),
        ),
    ] {
        assert_eq!(serial_flags(body), want, "{body}");
    }
}

#[test]
fn destructured_condition_properties_are_indexed_once_per_declaration() {
    let run = |source: &str, filename: &str| {
        let path = Path::new(filename);
        let allocator = Allocator::default();
        let source_type = no_mistakes_ts_facts::ast::source_type(path).expect("source type");
        let parsed = no_mistakes_ts_facts::ast::parse(path, &allocator, source, source_type);
        let built = oxc_semantic::SemanticBuilder::new()
            .with_build_nodes(true)
            .build(&parsed.program);
        let demand = pw_tests();
        let line_starts = std::iter::once(0)
            .chain(source.match_indices('\n').map(|(o, _)| o + 1))
            .collect();
        let mut collector = super::Collector {
            bindings: super::bindings::Bindings::new(&parsed.program, &built.semantic, false, true),
            demand,
            line_starts,
            locations: Vec::new(),
            read_constants: super::configs::ReadConstants::default(),
        };
        collector.collect_calls();
        (
            collector.read_constants.destructured_prop_visits.get(),
            collector.locations,
        )
    };
    let clean = include_str!(
        "../../../../../test-cases/rules/test-no-retries/fixture/configure-and-exports/tests/configure-destructured-env-clean.spec.ts"
    );
    let (clean_visits, clean_locs) = run(clean, "configure-destructured-env-clean.spec.ts");
    assert_eq!(clean_visits, 32);
    assert!(clean_locs.is_empty());
    let keys: String = (0..31).map(|i| format!("K{i}, ")).collect();
    let calls = "test.describe.configure({ mode: CI ? \"serial\" : \"parallel\" });\n".repeat(32);
    let serial_src = format!(
        "import {{ test }} from \"@playwright/test\";\nconst {{ {keys}CI }} = process.env;\n{calls}"
    );
    let (serial_visits, serial_locs) = run(&serial_src, "spec.ts");
    assert_eq!(serial_visits, 32);
    assert_eq!(
        serial_locs
            .iter()
            .filter(|l| matches!(l.shape, Shape::Serial(_)))
            .count(),
        32
    );
}
