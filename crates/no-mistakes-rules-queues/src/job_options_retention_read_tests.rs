use super::*;
use crate::extract_model::RetentionValue;
use no_mistakes_ts_facts::fx::FxHashSet;
use oxc_allocator::Allocator;
use oxc_parser::Parser;
use oxc_span::SourceType;

#[test]
fn method_properties_make_retention_values_unknown() {
    let source =
        include_str!("../../../test-cases/queue-ast-hop/job-option-memo/fixture/objects.ts");
    let allocator = Allocator::default();
    let parsed = Parser::new(&allocator, source, SourceType::ts()).parse();
    assert!(parsed.diagnostics.is_empty());
    let index = crate::extract_factory::queue_index(&parsed.program, &Default::default());
    let binding = index
        .object_bindings
        .lookup("memberMethods", parsed.program.span.end - 1)
        .unwrap();
    let mut active = FxHashSet::default();
    let evidence = object_retention(
        binding.value().unwrap(),
        &index.object_bindings,
        &mut active,
    );
    assert_eq!(
        evidence.get(JobRetentionKey::RemoveOnComplete),
        Some(RetentionValue::Unknown)
    );
    assert_eq!(
        evidence.get(JobRetentionKey::RemoveOnFail),
        Some(RetentionValue::Unknown)
    );
}
