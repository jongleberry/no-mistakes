use super::{collect_static_export_values, resolve_deferred_import, Access, FileValues};
use crate::facts::static_exports::StaticExportValues;
use crate::selectors::{
    extract_app_selectors, extract_app_selectors_from_program_from_visible_deferred,
    extract_app_selectors_with_regexes_from_visible,
};
use crate::test_support::{fixture_path, CountingSourceAccess};
use no_mistakes_ts_analysis::source_access::SourceAccess;
use no_mistakes_ts_facts::fx::PathSet;
use std::collections::{BTreeMap, HashMap};
use std::path::PathBuf;

fn snippet(parts: &[&str]) -> PathBuf {
    let mut all = vec!["ast-snippets", "selectors"];
    all.extend_from_slice(parts);
    no_mistakes_ts_facts::path_norm::normalize_path(&fixture_path(&all))
}

fn exports_of(name: &str) -> StaticExportValues {
    let path = snippet(&["dynamic-cross-file", name]);
    let source = std::fs::read_to_string(&path).unwrap();
    crate::ast::with_program(&path, &source, |program, _| {
        collect_static_export_values(&FileValues::new(&path, program))
    })
    .unwrap()
}

#[test]
fn only_static_values_of_one_file_are_resolved() {
    let path = snippet(&["static-values.tsx"]);
    let source = std::fs::read_to_string(&path).unwrap();
    let names: Vec<String> = source
        .split("data-")
        .skip(1)
        .filter_map(|rest| rest.split_once('=').map(|(name, _)| format!("data-{name}")))
        .collect();
    let selectors = extract_app_selectors(&path, &source, &names, &BTreeMap::new()).unwrap();
    let resolved: Vec<(&str, String)> = selectors
        .iter()
        .filter(|selector| selector.recovered)
        .map(|selector| (selector.attribute.as_str(), selector.display_value()))
        .collect();
    let expected = [
        ("data-alias", "base"),
        ("data-spread-before", "after-spread"),
        ("data-shorthand", "shorthand"),
        ("data-literal-key", "literal-key-value"),
        ("data-optional", "shorthand"),
        ("data-optional-computed", "shorthand"),
        ("data-optional-call", "function-expression"),
        ("data-read-only", "only-read"),
        ("data-recursive", "recursion-end"),
        ("data-outer", "outer-return"),
        ("data-null", "after-null"),
        ("data-nullish", "after-nullish"),
        ("data-added", "added-first"),
        ("data-added", "added-second"),
        ("data-and", "and-right"),
        ("data-or", "base"),
        ("data-wrapped", "base"),
        ("data-satisfies", "base"),
        ("data-braceless", "braceless-start"),
        ("data-chosen-by", "then-value"),
        ("data-called", "callback-start"),
        ("data-fallen", "or-start"),
        ("data-guarded", "guarded-start"),
        ("data-tried", "tried-start"),
        ("data-repeated", "repeated-start"),
        ("data-switched", "switched-start"),
        ("data-written-any", "written-any"),
        ("data-arrow-maybe", "arrow-maybe"),
    ];
    let mut expected: Vec<(&str, String)> = expected
        .iter()
        .map(|(name, value)| (*name, value.to_string()))
        .collect();
    let mut resolved = resolved;
    expected.sort();
    resolved.sort();
    assert_eq!(resolved, expected);
}

#[test]
fn a_helper_with_parameters_gives_nothing_unless_every_result_is_readable() {
    let path = snippet(&["helper-returns.tsx"]);
    let source = std::fs::read_to_string(&path).unwrap();
    let names = ["data-read".to_string(), "data-unread".to_string()];
    let selectors = extract_app_selectors(&path, &source, &names, &BTreeMap::new()).unwrap();
    let mut read: Vec<String> = selectors
        .iter()
        .filter(|selector| selector.recovered)
        .map(|selector| {
            assert_eq!(selector.attribute, "data-read");
            selector.display_value()
        })
        .collect();
    read.sort();
    let expected = [
        "broken",
        "caught",
        "exhaustive-a",
        "exhaustive-b",
        "if-else-a",
        "if-else-b",
        "looped",
        "no-default",
        "no-params",
        "null-or",
        "switch-a",
        "switch-b",
        "throws",
        "tried",
        "uncaught",
    ];
    let mut expected = expected.map(String::from);
    expected.sort();
    assert_eq!(read, expected);
}

#[test]
fn exports_say_what_each_way_of_reading_them_gives() {
    let exports = exports_of("exports.ts");
    let value = |name| exports.values(name, &Access::Value).to_vec();
    assert_eq!(value("LATER"), ["later"]);
    assert_eq!(value("fallback"), ["fallback"]);
    for unknown in ["replaced", "getSelector", "nothing", "missing"] {
        assert!(value(unknown).is_empty(), "{unknown}");
    }
    let member = |name, key: &str| {
        exports
            .values(name, &Access::Member(key.to_string()))
            .to_vec()
    };
    for name in ["renamed", "ALIASED", "default"] {
        assert_eq!(member(name, "one"), ["map-one"], "{name}");
        assert_eq!(
            exports.values(name, &Access::Members),
            ["map-one", "map-two"],
            "{name}"
        );
    }
    assert!(member("mutated", "key").is_empty());
    // A computed read may give any member but the written one.
    assert_eq!(exports.values("mutated", &Access::Members), ["kept"]);
    assert!(member("overridden", "key").is_empty());
    assert_eq!(exports.values("helper", &Access::Call), ["helper-return"]);
    assert!(exports.values("deferred", &Access::Call).is_empty());
}

#[test]
fn functions_that_call_each_other_are_walked_once() {
    let path = snippet(&["call-graph.tsx"]);
    let source = std::fs::read_to_string(&path).unwrap();
    let names = ["data-parsed".to_string()];
    let selectors = extract_app_selectors(&path, &source, &names, &BTreeMap::new()).unwrap();
    let mut resolved: Vec<String> = selectors
        .iter()
        .map(|selector| selector.display_value())
        .collect();
    let mut every: Vec<String> = (0..25).map(|index| format!("parse{index}")).collect();
    resolved.sort();
    every.sort();
    assert_eq!(resolved, every);

    let exports = crate::ast::with_program(&path, &source, |program, _| {
        collect_static_export_values(&FileValues::new(&path, program))
    })
    .unwrap();
    for name in &every {
        assert_eq!(exports.values(name, &Access::Call).len(), 25, "{name}");
    }
    // What one member found inside a cycle does not shorten the next.
    let member = |key: &str| exports.values("IDS", &Access::Member(key.into()));
    assert_eq!(member("a"), ["right", "left"]);
    assert_eq!(member("b"), ["left", "right"]);
}

#[test]
fn default_exports_keep_their_forms() {
    let value = |file, access| exports_of(file).values("default", &access).to_vec();
    assert_eq!(
        value("default-literal.ts", Access::Value),
        ["literal-default-val"]
    );
    assert_eq!(
        value("default-arrow-expr.ts", Access::Call),
        ["arrow-expr-val"]
    );
    assert_eq!(
        value("default-arrow-block.ts", Access::Call),
        ["arrow-block-val"]
    );
    assert_eq!(
        value("extras.ts", Access::Call),
        ["default-fn-val", "default-fn-else"]
    );
    assert_eq!(
        value("default-obj.ts", Access::Members),
        ["obj-a-val", "obj-b-val"]
    );
    assert_eq!(
        value("default-obj-computed.ts", Access::Members),
        ["static-val"]
    );
    // A computed key written later may be `a`.
    assert_eq!(
        value("default-obj-computed.ts", Access::Member("a".into())),
        ["static-val"]
    );
}

/// Line, string and origin of every selector of `page`, which must be the same
/// whether the imports are read at once or later.
fn read_both(page: &str, imported: &str) -> Vec<(usize, String, String)> {
    let page = snippet(&["dynamic-cross-file", page]);
    let imports = snippet(&["dynamic-cross-file", imported]);
    let visible: PathSet = [page.clone(), imports.clone()].into_iter().collect();
    let source = std::fs::read_to_string(&page).unwrap();
    let regexes =
        crate::selectors::compile_selector_regexes(&["data-pw".to_string()], &BTreeMap::new());
    let direct =
        extract_app_selectors_with_regexes_from_visible(&page, &source, &regexes, &visible, None)
            .unwrap();
    let deferred = crate::ast::with_program(&page, &source, |program, source| {
        extract_app_selectors_from_program_from_visible_deferred(
            &page,
            source,
            &FileValues::new(&page, program),
            &regexes,
            &visible,
            true,
        )
    })
    .unwrap();
    let exports = HashMap::from([(imports, exports_of(imported))]);
    let mut later = Vec::new();
    for selector in &deferred {
        let line = selector.line;
        let plain = |text| (line, text, format!("{:?}", selector.origin));
        let crate::selectors::AppSelectorValue::Exact(value) = &selector.value else {
            later.push(plain(selector.display_value()));
            continue;
        };
        match resolve_deferred_import(value, &exports) {
            Some(found) if found.values.is_empty() => {
                later.push(plain(format!("{{{}}}", found.raw)));
            }
            Some(found) => later.extend(
                found
                    .values
                    .into_iter()
                    .map(|value| (line, value.text, format!("{:?}", value.origin))),
            ),
            None => later.push(plain(value.clone())),
        }
    }
    later.sort();
    let mut now: Vec<_> = direct
        .iter()
        .map(|selector| {
            let origin = format!("{:?}", selector.origin);
            (selector.line, selector.display_value(), origin)
        })
        .collect();
    now.sort();
    assert_eq!(later, now);
    later
}

#[test]
fn deferred_imports_resolve_to_what_reading_the_file_gives() {
    let read: Vec<_> = read_both("mixed.tsx", "selectors.ts")
        .into_iter()
        .map(|(line, text, _)| (line, text))
        .collect();
    assert_eq!(
        read,
        [
            (6, "imported-const".to_string()),
            (6, "local".to_string()),
            (7, "imported-const".to_string()),
            (8, "imported-obj-a".to_string()),
            (9, "imported-fn-val".to_string()),
            (10, "{missing}".to_string()),
        ]
    );
    let bad = "\0no-mistakes-playwright-import:not-json";
    assert!(resolve_deferred_import(bad, &HashMap::new()).is_none());
}

#[test]
fn one_evaluation_is_one_function_called_with_equal_literals() {
    let read = read_both("calls.tsx", "helpers.ts");
    let origin = |line: usize| {
        let found = read.iter().find(|(at, ..)| *at == line);
        found.map(|(_, _, origin)| origin.as_str()).unwrap()
    };
    // The imported name, its aliases and the default export are one function.
    for line in [10, 11, 12, 13] {
        assert_eq!(origin(line), origin(9), "line {line}");
    }
    // Another argument or another function over the same helper is not.
    for line in [14, 15, 16] {
        assert_ne!(origin(line), origin(9), "line {line}");
    }
    assert_ne!(origin(15), origin(16));
    assert!(origin(17).contains("=\\\"a\\\""), "{}", origin(17));
}

#[test]
fn imported_files_are_read_through_the_prepared_source_store() {
    let page = snippet(&["dynamic-cross-file", "page.tsx"]);
    let visible: PathSet = [page.clone(), page.with_file_name("selectors.ts")]
        .into_iter()
        .collect();
    let store = CountingSourceAccess::default();
    let source = store.read_path(&page).unwrap();
    let after_page = store.physical_read_count();
    let regexes =
        crate::selectors::compile_selector_regexes(&["data-pw".to_string()], &BTreeMap::new());
    let extract = || {
        extract_app_selectors_with_regexes_from_visible(
            &page,
            &source,
            &regexes,
            &visible,
            Some(&store),
        )
        .unwrap()
    };
    extract();
    let after_import = store.physical_read_count();
    assert!(after_import > after_page);
    extract();
    assert_eq!(store.physical_read_count(), after_import);
}
