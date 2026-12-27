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
            standard_tests: true,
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

fn collect_exported_lists(src: &str) -> crate::test_reliability::ExportedProjectLists {
    let path = Path::new("vitest.projects.ts");
    let allocator = Allocator::default();
    let source_type = no_mistakes_ts_facts::ast::source_type(path).expect("source type");
    let parsed = no_mistakes_ts_facts::ast::parse(path, &allocator, src, source_type);
    let built = oxc_semantic::SemanticBuilder::new()
        .with_build_nodes(true)
        .build(&parsed.program);
    super::configs::collect_exported_project_lists(src, &parsed.program, &built.semantic)
}

#[test]
fn live_esm_imports_are_not_correlated_as_immutable() {
    let nested = "import { test } from \"@playwright/test\";\nimport { ci, clear } from \"./flags.js\";\nif (ci) { clear(); test.describe.configure({ retries: ci ? 0 : 2, mode: ci ? \"parallel\" : \"serial\" }); }\n";
    let (locs, _, _) = collect_stats(nested);
    assert!(locs
        .iter()
        .any(|l| matches!(l.shape, Shape::UnreadRetry(..))));
    assert!(locs
        .iter()
        .any(|l| matches!(l.shape, Shape::UnreadSerial(..))));
    assert!(!locs
        .iter()
        .any(|l| matches!(l.shape, Shape::Retry(_, Some(0)))));

    let top = "import { test } from \"@playwright/test\";\nimport { ci } from \"./flags.js\";\ntest.describe.configure({ retries: ci ? 2 : 0 });\n";
    let (locs, _, _) = collect_stats(top);
    assert!(locs
        .iter()
        .any(|l| matches!(l.shape, Shape::Retry(_, Some(2)))));
    assert!(!locs
        .iter()
        .any(|l| matches!(l.shape, Shape::UnreadRetry(..))));
}

#[test]
fn jest_replace_property_is_not_treated_as_readonly() {
    let src = "import { jest } from \"@jest/globals\";\nconst state = { ci: true };\nif (state.ci) { jest.replaceProperty(state, \"ci\", false); jest.retryTimes(state.ci ? 0 : 2); }\n";
    let (locs, _, _) = collect_stats(src);
    assert!(locs
        .iter()
        .any(|l| matches!(l.shape, Shape::UnreadRetry(..))));
    assert!(!locs
        .iter()
        .any(|l| matches!(l.shape, Shape::Retry(_, Some(0)))));
}

#[test]
fn exported_project_lists_observe_post_export_const_mutations() {
    let obj_src = "const opts = { retry: 0 };\nexport default { test: opts };\nopts.retry = 2;\n";
    let exported_obj = collect_exported_lists(obj_src);
    let vitest_obj = &exported_obj.projects["default"].vitest;
    assert!(vitest_obj
        .iter()
        .any(|l| matches!(l.shape, Shape::UnreadRetry(..))));
    assert!(!vitest_obj
        .iter()
        .any(|l| matches!(l.shape, Shape::Retry(_, Some(0)))));

    let list_src =
        "const opts = { retry: 0 };\nexport default [{ test: opts }];\nopts.retry = 2;\n";
    let exported_list = collect_exported_lists(list_src);
    let vitest_list = &exported_list.lists["default"].vitest;
    assert!(vitest_list
        .iter()
        .any(|l| matches!(l.shape, Shape::UnreadRetry(..))));
    assert!(!vitest_list
        .iter()
        .any(|l| matches!(l.shape, Shape::Retry(_, Some(0)))));
}

#[test]
fn env_comparisons_against_non_string_const_aliases_are_unanalyzable() {
    let base = "const expected = 1; test.describe.configure({ mode: process.env.CI === expected ? \"serial\" : \"parallel\", retries: process.env.CI === expected ? 2 : 0 });";
    let (locs, _, _) = collect_stats(&format!(
        "import {{ test }} from \"@playwright/test\";\n{base}\n"
    ));
    let has = |f: fn(&Shape) -> bool| locs.iter().any(|l| f(&l.shape));
    assert!(has(|s| matches!(s, Shape::UnreadSerial(..))));
    assert!(has(|s| matches!(s, Shape::UnreadRetry(..))));
    assert!(!has(|s| matches!(
        s,
        Shape::Serial(_) | Shape::Retry(_, Some(2))
    )));
    let cases = [
        ("const v = -1;", "v", (false, true)),
        ("const v = {};", "v", (false, true)),
        ("const v = NaN;", "v", (false, true)),
        ("function v() {}", "v", (false, true)),
        ("const v = process.env;", "v", (false, true)),
        ("const { v } = { v: 1 };", "v", (false, true)),
        ("const [v] = [1];", "v", (false, true)),
        ("", "process.env.CI", (false, true)),
        ("", "process.env.OTHER", (true, false)),
        ("const expected = \"true\";", "expected", (true, false)),
    ];
    for (decl, rhs, want) in cases {
        let body = format!(
            "{decl} test.describe.configure({{ retries: process.env.CI === {rhs} ? 2 : 0 }});"
        );
        assert_eq!(retry_flags(&body), want, "{decl} / {rhs}");
    }
}

#[test]
fn unknown_runtime_bindings_cover_ambient_and_callback_params() {
    for (body, want) in [
        ("declare const flag: boolean; const opts = { retries: 2 }; if (flag) opts.retries = 0; test.describe.configure(opts);", (true, true)),
        ("export function run(flag: boolean) { const opts = { retries: 2 }; if (flag) opts.retries = 0; test.describe.configure(opts); }", (false, true)),
        ("let x = process.env.FLAG; const opts = { retries: 2 }; if (x) opts.retries = 0; test.describe.configure(opts);", (false, true)),
        ("declare const items: boolean[]; for (const y of items) { const opts = { retries: 2 }; if (y) opts.retries = 0; test.describe.configure(opts); }", (false, true)),
    ] {
        assert_eq!(retry_flags(body), want, "{body}");
    }
}
