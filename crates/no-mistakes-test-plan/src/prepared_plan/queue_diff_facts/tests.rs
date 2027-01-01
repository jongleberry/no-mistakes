use super::parse_file_facts;
use no_mistakes_core::config::v2::schema::QueueFactoryRoles;

#[test]
fn diff_preimage_parsing_does_not_replace_the_current_source() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("worker.ts");
    let current = "import { current } from \"./current\";\nexport const value = current;\n";
    let preimage = "import { before } from \"./before\";\nexport const value = before;\n";
    let roles = QueueFactoryRoles::default();

    no_mistakes_ts_facts::ast::with_request_parse_cache(|| {
        assert!(parse_file_facts(&path, preimage.to_owned(), &[], &roles).is_some());
        let parsed =
            no_mistakes_ts_facts::ast::with_program(&path, current, |_, source| source.to_owned())
                .unwrap();
        assert_eq!(parsed, current);
    });
}
