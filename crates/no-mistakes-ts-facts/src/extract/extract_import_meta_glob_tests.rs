use super::*;
use oxc_parser::Parser;
use std::path::Path;

/// Importers of the saved Vite fixtures whose glob is an unknown import.
const COMPUTED: &[&str] = &[
    "bare-base-positive",
    "bare-positive",
    "bare-positive-negative",
    "bare-positive-with-pattern",
    "bare-unresolved-negative",
    "bare-unresolved-negative-eager",
    "bare-unresolved-positive",
    "brace-cap",
    "brace-leading",
    "brace-range",
    "option-computed-key",
    "option-getter",
    "option-identifier",
    "option-method-other",
    "option-object-identifier",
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
        assert_eq!(
            (glob.base.as_deref(), glob.eager, glob.exhaustive),
            (base, eager, exhaustive),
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
fn an_alias_pattern_is_recorded_so_an_unresolved_one_is_never_silent() {
    let facts = facts_of("import-meta-glob-vite", "bare-unresolved-negative-eager");
    assert!(facts
        .imports
        .iter()
        .any(|import| import.computed && import.specifier == "!~missing/private.ts"));
    assert!(facts.namespaces.import_meta_globs[0].eager);
}
