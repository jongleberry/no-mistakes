use super::extract_with_arguments;
use oxc_allocator::Allocator;
use oxc_parser::Parser;
use oxc_span::SourceType;

#[test]
fn rate_limit_member_mutations_and_factory_replacements_preserve_uncertainty() {
    let path = crate::test_support::rule_fixture_root("queue-rate-limit-error-delay/coverage")
        .join("coverage.mjs");
    let source = std::fs::read_to_string(path).unwrap();
    let allocator = Allocator::default();
    let parsed = Parser::new(&allocator, &source, SourceType::mjs()).parse();
    assert!(parsed.diagnostics.is_empty(), "{:?}", parsed.diagnostics);
    let facts = extract_with_arguments(&parsed.program, true);
    let provenance = facts.path_provenance.unwrap();
    for label in [
        "update",
        "delete",
        "compound",
        "conditional",
        "computed",
        "known",
    ] {
        let construct = format!("new Worker.RateLimitError(\"{label}\")");
        let offset = u32::try_from(source.find(&construct).unwrap()).unwrap();
        let evidence = &provenance.instance_properties[&offset];
        assert!(evidence.opaque_mutation, "{label}: {evidence:?}");
        assert!(
            !evidence.properties.contains_key("delayMs"),
            "{label}: {evidence:?}"
        );
        assert!(
            !evidence.positive_through_throws.contains("delayMs"),
            "{label}: {evidence:?}"
        );
    }
    let offset = source
        .find("new Worker.RateLimitError(\"destructured\")")
        .unwrap();
    let evidence = &provenance.instance_properties[&u32::try_from(offset).unwrap()];
    assert!(evidence.untracked_alias, "{evidence:?}");
    for (label, call_derived) in [
        ("multi", true),
        ("destructuring", true),
        ("call", true),
        ("builtin", false),
    ] {
        let construct = format!("new Constructor(\"{label}\")");
        let offset = u32::try_from(source.find(&construct).unwrap()).unwrap();
        assert_eq!(
            provenance.call_derived_constructs.contains(&offset),
            call_derived,
            "{label}"
        );
    }
}
