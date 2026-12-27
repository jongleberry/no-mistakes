use super::{Location, Shape, SourceDemand};
use oxc_allocator::Allocator;
use std::path::Path;

fn collect_stats(src: &str) -> (Vec<Location>, usize, usize) {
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
    (
        c.locations,
        c.read_constants.fn_cache.alias_binding_visits.get(),
        c.read_constants.write_scans.get(),
    )
}

fn retry_flags(body: &str) -> (bool, bool) {
    let src = format!("import {{ test }} from \"@playwright/test\";\n{body}\n");
    let (locs, _, _) = collect_stats(&src);
    (
        locs.iter()
            .any(|l| matches!(l.shape, Shape::Retry(_, Some(2)))),
        locs.iter()
            .any(|l| matches!(l.shape, Shape::UnreadRetry(..))),
    )
}

#[test]
fn distinct_destructured_sources_avoid_cross_product_alias_expansion() {
    let decls: String = (0..32)
        .map(|i| format!("const opts{i} = {{ retries: 0 }};\n"))
        .collect();
    let keys: String = (0..32).map(|i| format!("p{i}, ")).collect();
    let props: String = (0..32).map(|i| format!("p{i}: opts{i}, ")).collect();
    let calls: String = (0..32)
        .map(|i| format!("test.describe.configure(opts{i});\n"))
        .collect();
    let src = format!(
        "import {{ test }} from \"@playwright/test\";\n{decls}const {{ {keys} }} = {{ {props} }};\n{calls}"
    );
    let (locs, binding_visits, write_scans) = collect_stats(&src);
    assert_eq!(
        binding_visits, 32,
        "expected single destructuring expansion across distinct sources"
    );
    assert!(
        write_scans <= 70,
        "expected linear write scans across distinct sources, got {write_scans}"
    );
    assert_eq!(
        locs.iter()
            .filter(|l| matches!(l.shape, Shape::Retry(_, Some(0))))
            .count(),
        32
    );
    assert!(!locs
        .iter()
        .any(|l| matches!(l.shape, Shape::UnreadRetry(..))));

    let mutated = "const opts0 = { retries: 2 }; const opts1 = { retries: 2 }; const { p0, p1 } = { p0: opts0, p1: opts1 }; p1.retries = 0; test.describe.configure(opts0); test.describe.configure(opts1);";
    assert_eq!(retry_flags(mutated), (false, true));
}

#[test]
fn class_instance_field_initializers_observe_later_const_writes() {
    for (body, want) in [
        ("const opts = { retries: 2 }; class Config { value = test.describe.configure(opts); } opts.retries = 0; new Config();", (false, true)),
        ("const opts = { retries: 2 }; class Config { accessor value = test.describe.configure(opts); } opts.retries = 0; new Config();", (false, true)),
        ("const opts = { retries: 2 }; class Config { static value = test.describe.configure(opts); } opts.retries = 0;", (true, false)),
    ] {
        assert_eq!(retry_flags(body), want, "{body}");
    }
}
