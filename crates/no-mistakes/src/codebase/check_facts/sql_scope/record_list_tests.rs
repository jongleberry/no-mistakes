//! A local list of imported records needs importer proof from files outside the
//! rule's `include`, even when nothing else asks for it.
use super::tests::{collect_single, prepared};
use super::{eligible, PathBuf};

#[test]
fn a_record_list_lookup_collects_importer_evidence_outside_include() {
    let saved = crate::test_support::materialize_saved_fixture(&PathBuf::from(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/check-facts/sql-record-list/fixture"
    )));
    let root = crate::codebase::ts_resolver::normalize_path(saved.path());
    let files = crate::codebase::ts_source::discover_files(&root, &[]);
    let sources = crate::codebase::rules::source_store_for_files(&files);
    let config = crate::config::v2::load_v2_config(&root, None).unwrap();
    let narrow = prepared(&root, &files, &config);
    assert!(eligible(&narrow, None));
    let facts = collect_single(&root, files.clone(), narrow);
    let findings =
        crate::codebase::rules::postgres_required_predicates::check_with_files_sources_and_facts(
            &root, &config, &files, &sources, &facts,
        )
        .unwrap();
    let messages: Vec<_> = findings.iter().map(|f| f.message.as_str()).collect();
    assert_eq!(messages.len(), 1, "{messages:#?}");
    assert!(
        messages[0].contains("queries against cats"),
        "{messages:#?}"
    );
}
