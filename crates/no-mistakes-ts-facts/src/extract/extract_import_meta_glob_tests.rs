use super::*;
use oxc_parser::Parser;
use std::path::Path;

/// Importers of the saved Vite fixtures whose glob is an unknown import.
const COMPUTED: &[&str] = &[
    "argument-spread",
    "bare-base-positive",
    "bare-positive",
    "bare-positive-negative",
    "bare-positive-with-pattern",
    "brace-cap",
    "brace-range",
    "extglob-at",
    "extglob-not",
    "extglob-plus",
    "extglob-question",
    "extglob-star",
    "option-case-insensitive",
    "option-computed-key",
    "option-getter",
    "option-identifier",
    "option-import-identifier",
    "option-method-other",
    "option-object-identifier",
    "option-query-identifier",
    "option-query-object-identifier",
    "option-unknown-identifier",
    "option-unknown-literal",
    "spread-call",
    "spread-computed-key",
    "spread-identifier",
    "star-bare-positive",
];

fn facts_of(fixture: &str, importer: &str) -> ImportFacts {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures")
        .join(fixture)
        .join("app")
        .join(format!("{importer}.ts"));
    let source = std::fs::read_to_string(path).unwrap();
    let allocator = Allocator::default();
    let parsed = Parser::new(&allocator, &source, SourceType::ts()).parse();
    extract_import_facts_from_program_with_source(&parsed.program, &source)
}

#[test]
fn glob_calls_are_computed_exactly_when_the_analyzer_cannot_prove_them() {
    for fixture in ["import-meta-glob-vite", "import-meta-glob-vite-star"] {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures")
            .join(fixture)
            .join("app");
        for entry in std::fs::read_dir(dir).unwrap() {
            let name = entry
                .unwrap()
                .path()
                .file_stem()
                .unwrap()
                .to_string_lossy()
                .into_owned();
            let facts = facts_of(fixture, &name);
            let computed = facts.imports.iter().any(|import| import.computed);
            assert_eq!(
                computed,
                COMPUTED.contains(&name.as_str()),
                "{fixture}/{name}"
            );
        }
    }
}

#[test]
fn options_apply_in_property_order_with_inline_spreads() {
    let cases = [
        ("spread-base-after", Some("/src/routes"), false, false),
        ("spread-base-before", Some("/routes"), false, false),
        ("spread-base-nested", Some("/src/routes"), false, false),
        ("spread-eager-after", None, false, false),
        ("spread-eager-before", None, true, false),
        ("spread-exhaustive-on", None, false, true),
        ("spread-exhaustive-off", None, false, false),
        ("spread-empty", None, true, false),
        ("spread-other-options", None, true, false),
        ("spread-null", None, true, false),
        ("spread-undefined", None, true, false),
        ("spread-computed-key", None, false, false),
        ("option-expression", None, true, false),
        ("option-not-one", None, false, false),
        ("option-computed-key", None, true, false),
        ("option-import-literal", None, false, false),
        ("option-query-string", None, false, false),
        ("option-query-object", None, false, false),
        ("option-as-literal", None, false, false),
        ("option-unknown-literal", None, false, false),
        ("option-case-insensitive", None, false, false),
        ("route-group", None, false, false),
        ("route-group-escaped", None, false, false),
    ];
    for (importer, base, eager, exhaustive) in cases {
        let facts = facts_of("import-meta-glob-vite", importer);
        // The visitor reaches a call twice; both facts must agree.
        let globs = &facts.namespaces.import_meta_globs;
        let glob = &globs[0];
        assert!(
            globs.iter().all(|other| other == glob),
            "{importer}: {globs:?}"
        );
        // Only `option-import-literal` and the spread carry a readable `import`.
        assert_eq!(
            (
                glob.base.as_deref(),
                glob.eager,
                glob.exhaustive,
                glob.import_name.is_some()
            ),
            (
                base,
                eager,
                exhaustive,
                ["option-import-literal", "spread-other-options"].contains(&importer)
            ),
            "{importer}"
        );
    }
}

#[test]
fn an_unreadable_glob_records_no_fact() {
    for importer in [
        "brace-cap",
        "brace-range",
        "spread-identifier",
        "option-identifier",
    ] {
        let facts = facts_of("import-meta-glob-vite", importer);
        assert!(facts.namespaces.import_meta_globs.is_empty(), "{importer}");
    }
}

#[test]
fn a_positive_double_star_is_computed_and_the_other_patterns_stay_in_the_fact() {
    let facts = facts_of("import-meta-glob-vite", "bare-positive-negative");
    assert!(facts
        .imports
        .iter()
        .any(|import| import.computed && import.specifier == "**/public.ts"));
    assert_eq!(
        facts.namespaces.import_meta_globs[0].patterns,
        ["../routes/*.ts", "**/public.ts", "!**/private.ts"]
    );
    let facts = facts_of("import-meta-glob-vite", "bare-negative");
    assert!(facts.imports.iter().all(|import| !import.computed));
    assert_eq!(
        facts.namespaces.import_meta_globs[0].patterns,
        ["../routes/*.ts", "!**/private.ts"]
    );
}

#[test]
fn an_alias_pattern_is_a_separate_fact_and_never_a_computed_import() {
    let facts = facts_of("import-meta-glob-vite", "bare-unresolved-negative-eager");
    assert!(facts.imports.iter().all(|import| !import.computed));
    let glob = &facts.namespaces.import_meta_globs[0];
    assert_eq!(glob.alias_inputs, ["!~missing/private.ts"]);
    assert!(glob.eager);
    let facts = facts_of("import-meta-glob-vite", "bare-negative");
    assert!(facts.namespaces.import_meta_globs[0]
        .alias_inputs
        .is_empty());
}

#[test]
fn plain_parentheses_are_literal_and_extglob_groups_are_unknown() {
    let group = facts_of("import-meta-glob-vite", "route-group");
    assert!(group.imports.iter().all(|import| !import.computed));
    assert_eq!(
        group.namespaces.import_meta_globs[0].patterns,
        ["../(marketing)/*.ts"]
    );
    let escaped = facts_of("import-meta-glob-vite", "route-group-escaped");
    assert!(escaped.imports.iter().all(|import| !import.computed));
    let extglob = facts_of("import-meta-glob-vite", "extglob-at");
    assert!(extglob.imports.iter().any(|import| import.computed));
}

/// Every other reader of `ExtractedImport.computed` (SQL load gaps, coverage,
/// the Postgres engine, selector folding, the other rules) sees only these
/// facts, so an alias glob must add no computed import for any of them.
#[test]
fn an_alias_glob_adds_no_computed_import_for_any_reader() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/import-meta-glob-alias-workspace/packages/app/src");
    let mut checked = 0;
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().is_none_or(|extension| extension != "ts") {
            continue;
        }
        let source = std::fs::read_to_string(&path).unwrap();
        let allocator = Allocator::default();
        let parsed = Parser::new(&allocator, &source, SourceType::ts()).parse();
        let facts = extract_import_facts_from_program_with_source(&parsed.program, &source);
        assert!(
            facts.imports.iter().all(|import| !import.computed),
            "{path:?}"
        );
        let glob = &facts.namespaces.import_meta_globs[0];
        let clean = path.file_name().is_some_and(|name| name == "clean.ts");
        assert_eq!(glob.alias_inputs.is_empty(), clean, "{path:?}");
        checked += 1;
    }
    assert_eq!(checked, 8);
}
