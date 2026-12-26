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
        match expected {
            None => assert!(
                locations.is_empty(),
                "expected clean for `{expr}`, got {} locations",
                locations.len()
            ),
            Some("serial") => assert!(
                matches!(
                    locations.as_slice(),
                    [Location {
                        shape: Shape::Serial("Playwright describe serial mode"),
                        ..
                    }]
                ),
                "expected Serial for `{expr}`, got {} locations",
                locations.len()
            ),
            Some("unread") => assert!(
                matches!(
                    locations.as_slice(),
                    [Location {
                        shape: Shape::UnreadSerial("Playwright describe serial mode"),
                        ..
                    }]
                ),
                "expected UnreadSerial for `{expr}`, got {} locations",
                locations.len()
            ),
            Some(other) => unreachable!("unexpected expectation {other}"),
        }
    }
}

fn collect_full(source: &str) -> Vec<Location> {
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
    super::collect(demand, source, &parsed.program, &built.semantic)
}

#[test]
fn same_line_configure_calls_preserve_other_receiver_unread_serial() {
    let source = "\
import { test } from \"@playwright/test\";
import { customA, customB } from \"./helpers\";
declare const flag: boolean;
declare function chooseMode(): boolean;
const other = flag ? customA : customB;
other.describe.configure({ mode: \"serial\" }); test.describe.configure({ mode: chooseMode() ? \"serial\" : \"parallel\" });
";
    let locations = collect_full(source);
    assert_eq!(locations.len(), 2, "expected both call locations");
    assert!(locations.iter().any(|loc| matches!(
        loc.shape,
        Shape::Serial("Playwright describe serial mode")
    ) && !loc.playwright_candidates.is_empty()));
    assert!(locations.iter().any(|loc| matches!(
        loc.shape,
        Shape::UnreadSerial("Playwright describe serial mode")
    ) && loc.playwright_candidates.is_empty()));

    let same_call = "\
import { test } from \"@playwright/test\";
declare const flag: boolean;
declare function chooseMode(): boolean;
test.describe.configure(flag ? { mode: \"serial\" } : { mode: chooseMode() ? \"serial\" : \"parallel\" });
";
    let same_call_locations = collect_full(same_call);
    assert_eq!(
        same_call_locations.len(),
        1,
        "expected dedup within one call"
    );
    assert!(matches!(
        same_call_locations[0].shape,
        Shape::Serial("Playwright describe serial mode")
    ));
}
