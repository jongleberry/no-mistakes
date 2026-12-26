use super::{collect_static_export_values, resolve_deferred_import, Access, FileValues};
use crate::facts::static_exports::StaticExportValues;
use crate::selectors::{
    extract_app_selectors, extract_app_selectors_from_program_from_visible_deferred,
    extract_app_selectors_with_regexes_from_visible,
};
use crate::test_support::{fixture_path, CountingSourceAccess};
use no_mistakes_ts_analysis::playwright_selectors::{Certainty, Origin};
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
    let (uncertain, sure): (Vec<_>, Vec<_>) = selectors
        .iter()
        .filter(|selector| selector.recovered)
        .partition(|selector| selector.certainty != Certainty::Sure);
    // A module name that something writes, and a call that may give no string.
    let uncertain: Vec<_> = uncertain.iter().map(|one| one.display_value()).collect();
    // Also what a write was made from, and a helper that a write may not reach.
    assert_eq!(
        uncertain,
        [
            "module-maybe",
            // Written over in the module, and read in a function declaration.
            "rebound-object",
            "recursion-end",
            "rebound-helper",
            "counter",
            "key-save",
            "const-row",
            "suffixed-old",
            "passed-old",
            "swap-old",
            "append-old",
            "step-old",
            "default-old",
            "list-old",
            "helper-fallback",
            "early-a",
            "map-a",
            "make-a",
            "via-a",
        ]
    );
    let resolved: Vec<(&str, String)> = sure
        .into_iter()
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
        ("data-outer", "outer-return"),
        ("data-null", "after-null"),
        ("data-nullish", "after-nullish"),
        ("data-looped", "looped"),
        ("data-looped", "loop-old"),
        ("data-headed", "headed-start"),
        ("data-lazy", "lazy-old"),
        ("data-short", "short-old"),
        ("data-added", "added-second"),
        ("data-tick", "tick-const"),
        ("data-tick-helper", "tick-helper"),
        ("data-tick-member", "tick-member"),
        ("data-tick-key", "tick-member"),
        ("data-tick-branch", "tick-on"),
        ("data-tick-branch", "tick-off"),
        ("data-tick-and", "tick-and"),
        ("data-tick-written-any", "key-other"),
        ("data-optional-key", "pair-save"),
        ("data-optional-tick", "pair-remove"),
        ("data-quoted-computed", "quoted-computed"),
        ("data-row", "const-row"),
        ("data-row-arrow", "tick-row"),
        ("data-row-const", "const-row"),
        ("data-late", "late-fallback"),
        ("data-other", "other-kept"),
        ("data-either", "either-new"),
        ("data-either", "either-kept"),
        ("data-drafted", "draft-final"),
        ("data-read-first", "early-kept"),
        ("data-read-first", "early-late"),
        ("data-nested", "nested-final"),
        ("data-nested", "nested-later"),
        ("data-object", "object-final"),
        ("data-any-object", "object-final"),
        ("data-hoisted", "early-b"),
        ("data-hoisted-member", "map-b"),
        ("data-hoisted-call", "make-b"),
        ("data-hoisted-via", "via-b"),
        ("data-hoisted-inner", "inner-b"),
        ("data-placed", "placed-b"),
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
fn a_helper_with_parameters_keeps_what_can_be_read_and_says_how_sure_it_is() {
    let path = snippet(&["helper-returns.tsx"]);
    let source = std::fs::read_to_string(&path).unwrap();
    let names = ["data-read".to_string(), "data-unread".to_string()];
    let selectors = extract_app_selectors(&path, &source, &names, &BTreeMap::new()).unwrap();
    let values = |attribute: &str, certainty| {
        let mut values: Vec<String> = selectors
            .iter()
            .filter(|one| one.attribute == attribute && one.certainty == certainty)
            .map(|one| one.display_value())
            .collect();
        values.sort();
        values
    };
    // Without parameters, each result is as sure as the branch of a ternary.
    assert_eq!(values("data-read", Certainty::Sure), ["no-params"]);
    assert!(values("data-read", Certainty::Partial).is_empty());
    let partial = [
        "via-helper",
        "via-local",
        "via-local",
        "via-member",
        "via-missing",
        "via-rest",
    ];
    assert_eq!(values("data-unread", Certainty::Partial), partial);
    let read = values("data-read", Certainty::OneOf);
    let expected = [
        "broken",
        "caught",
        "exhaustive-a",
        "exhaustive-b",
        "if-else-a",
        "if-else-b",
        "looped",
        "no-default",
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
    // A computed read may give any member. The written one may be gone.
    let any = exports.values("mutated", &Access::Members);
    assert_eq!(any, ["mutated", "kept"]);
    assert_eq!(any[0].certainty, Certainty::Partial);
    assert_eq!(any[1].certainty, Certainty::Sure);
    assert!(member("overridden", "key").is_empty());
    // A name that is written later is read from its writes, and stays unsure.
    let partial = |found: &[crate::facts::static_exports::StaticValue], text: &str| {
        assert_eq!(found, [text]);
        assert_eq!(found[0].certainty, Certainty::Partial, "{text}");
    };
    for name in ["filled", "refilled", "chosen"] {
        partial(exports.values(name, &Access::Value), name);
    }
    partial(exports.values("getter", &Access::Call), "getter-fallback");
    partial(&member("remapped", "save"), "remapped-final");
    partial(
        exports.values("remapped", &Access::Members),
        "remapped-final",
    );
    assert_eq!(member("quoted", "a-b"), ["quoted-key"]);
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
    use Access::{Call, Member, Members, Value};
    for (file, access, expected) in [
        ("default-literal.ts", Value, "literal-default-val"),
        ("default-arrow-expr.ts", Call, "arrow-expr-val"),
        ("default-arrow-block.ts", Call, "arrow-block-val"),
        ("default-obj-computed.ts", Members, "static-val"),
        // A computed key written later may be `a`.
        ("default-obj-computed.ts", Member("a".into()), "static-val"),
    ] {
        assert_eq!(value(file, access), [expected], "{file}");
    }
    assert_eq!(
        value("extras.ts", Call),
        ["default-fn-val", "default-fn-else"]
    );
    assert_eq!(value("default-obj.ts", Members), ["obj-a-val", "obj-b-val"]);
}

fn how(origin: &Option<Origin>, certainty: Certainty) -> String {
    format!("{origin:?} {certainty:?}")
}

/// Line, string, and origin with certainty, of every selector of `page`, which must be the same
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
        let plain = |text| (line, text, how(&selector.origin, selector.certainty));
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
                    .map(|value| (line, value.text, how(&value.origin, value.certainty))),
            ),
            None => later.push(plain(value.clone())),
        }
    }
    later.sort();
    let mut now: Vec<_> = direct
        .iter()
        .map(|selector| {
            let origin = how(&selector.origin, selector.certainty);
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
    // A string beside an import that has no value is not sure to be the result.
    let partial = read_both("partial.tsx", "selectors.ts");
    let read: Vec<_> = partial
        .iter()
        .map(|(line, text, how)| (*line, text.as_str(), how.rsplit(' ').next().unwrap()))
        .collect();
    assert_eq!(
        read,
        [
            (10, "or-missing", "Partial"),
            (11, "imported-const", "OneOf"),
            (11, "or-const", "OneOf"),
            (12, "imported-fn-val", "Sure"),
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
    // Backticks without a placeholder are the same argument.
    assert_eq!(origin(18), origin(17));
}

#[test]
fn a_key_that_never_changes_reads_one_member() {
    let read = read_both("computed-keys.tsx", "keys.ts");
    let at = |line: usize| {
        let found = read.iter().filter(|(at, ..)| *at == line);
        let found =
            found.map(|(_, text, how)| format!("{text} {}", how.rsplit(' ').next().unwrap()));
        found.collect::<Vec<_>>().join(", ")
    };
    let elsewhere = "map-drop OneOf, map-save OneOf";
    let any = "map-drop Sure, map-save Sure";
    let expected = [
        "map-save Sure",
        "far-drop Sure",
        elsewhere,
        elsewhere,
        elsewhere,
        "far-drop OneOf, far-save OneOf",
        "only-save OneOf",
        elsewhere,
        // The key is a prop, unknown, written to, or not a literal.
        any,
        any,
        any,
        any,
        any,
        any,
        any,
        // A written member may be gone, and hides what a key in brackets names.
        "step-1 Sure, step-2 Partial",
        "step-1 Partial, step-2 Partial",
        "map-save Sure",
        "map-drop Sure",
        "far-save Sure",
        "far-save Sure",
        "far-drop Sure",
        "{inner} Sure",
        "{others} Sure",
        "hidden-drop Partial, hidden-save Partial",
        "spread-save Partial",
        "{HIDDEN.save} Sure",
    ];
    let lines: Vec<String> = (17..17 + expected.len()).map(at).collect();
    assert_eq!(lines, expected);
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

#[test]
fn selector_map_reads_keep_only_the_named_candidate() {
    let reads = read_both("member-reads.tsx", "member-ids.ts");
    assert_eq!(reads.len(), 6, "{reads:?}");
    for (index, (line, text, origin)) in reads.iter().enumerate() {
        let expected = ["local-save", "remote-save", "shared-save"][index / 2];
        assert_eq!(*line, 5 + index);
        assert_eq!(text, expected);
        assert!(origin.ends_with(" Partial"), "{origin}");
    }
}
