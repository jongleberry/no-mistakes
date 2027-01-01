//! A local list of imported records needs importer proof from files outside the
//! rule's `include`, even when nothing else asks for it.
use super::sql_scope::{collect_single, prepared};
use no_mistakes_core::codebase::check_facts::sql_scope::eligible;
use no_mistakes_core::codebase::check_facts::SqlFactContext as _;
use std::path::PathBuf;

#[test]
fn a_record_list_lookup_collects_importer_evidence_outside_include() {
    let saved = no_mistakes_core::test_support::materialize_saved_fixture(&PathBuf::from(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/check-facts/sql-record-list/fixture"
    )));
    let root = no_mistakes_core::codebase::ts_resolver::normalize_path(saved.path());
    let files = no_mistakes_core::codebase::ts_source::discover_files(&root, &[]);
    let config = no_mistakes_core::config::v2::load_v2_config(&root, None).unwrap();
    let narrow = prepared(&root, &files, &config);
    assert!(eligible(&narrow, None));
    let facts = collect_single(&root, files.clone(), narrow);
    let profiles =
        no_mistakes_register_postgres::postgres::configured_embedded_sql_options_for_checks(
            &config,
        )
        .unwrap();
    let has_cats_query = files.iter().any(|path| {
        no_mistakes_core::codebase::dependencies::extract::is_indexable(path)
            && profiles.iter().any(|profile| {
                facts
                    .postgres_statements(path, Some(profile))
                    .is_ok_and(|statements| {
                        statements.iter().any(|stmt| {
                            stmt.selects
                                .iter()
                                .any(|select| select.tables.iter().any(|t| t.contains("cats")))
                        })
                    })
            })
    });
    assert!(
        has_cats_query,
        "expected imported record list query against cats"
    );
}
