use no_mistakes_dynamodb_engine::extract_file_facts;
use std::path::Path;

#[test]
fn neutral_factory_senders_reach_analysis_without_inventing_operations() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/dynamodb-access-safety/fixture/neutral-factory");
    for file in ["sender.ts", "bus.ts"] {
        let path = root.join(file);
        let source = std::fs::read_to_string(&path).unwrap();
        assert!(no_mistakes_dynamodb_engine::ts::has_ts_dynamodb_hint(
            &source,
            &[]
        ));
        let facts = extract_file_facts(&path, file, &source, &[]).unwrap();
        assert!(facts.operations.is_empty());
        assert!(facts.parse_error.is_none());
    }
}
