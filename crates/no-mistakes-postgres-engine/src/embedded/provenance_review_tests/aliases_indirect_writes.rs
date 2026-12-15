use super::{assert_sites, site, EmbeddedSqlOptions};

#[test]
fn namespace_export_writes_share_named_import_origin() {
    let options = EmbeddedSqlOptions::configured(
        "@example/db",
        &["connection".into(), "other".into(), "query".into()],
    );
    assert_sites(
        "review-cross-form-export-write.ts",
        &options,
        &[
            site(
                7,
                "left.query('SELECT id FROM before_export_write')",
                Some("SELECT id FROM before_export_write"),
            ),
            site(9, "left.query('SELECT id FROM after_export_write')", None),
            site(
                10,
                "other.query('SELECT id FROM other_export_unaffected')",
                Some("SELECT id FROM other_export_unaffected"),
            ),
            site(
                12,
                "left.query('SELECT id FROM after_computed_export_write')",
                None,
            ),
        ],
    );
}

#[test]
fn namespace_export_and_whole_namespace_transfer_have_distinct_reach() {
    let options = EmbeddedSqlOptions::configured(
        "@example/db",
        &["connection".into(), "other".into(), "query".into()],
    );
    assert_sites(
        "review-cross-form-export-transfer.ts",
        &options,
        &[
            site(
                8,
                "left.query('SELECT id FROM before_export_transfer')",
                Some("SELECT id FROM before_export_transfer"),
            ),
            site(
                10,
                "left.query('SELECT id FROM after_export_transfer')",
                Some("SELECT id FROM after_export_transfer"),
            ),
            site(
                11,
                "other.query('SELECT id FROM other_export_before_namespace_transfer')",
                Some("SELECT id FROM other_export_before_namespace_transfer"),
            ),
            site(
                13,
                "other.query('SELECT id FROM other_export_after_namespace_transfer')",
                None,
            ),
        ],
    );
}

#[test]
fn same_file_constructor_query_write_is_unanalyzable() {
    let options = EmbeddedSqlOptions::configured("@example/db", &["pool".into()]);
    assert_sites(
        "review-imported-pool-indirect-write-new.ts",
        &options,
        &[site(
            11,
            "pool.query(\"SELECT id FROM users WHERE x = 1\")",
            None,
        )],
    );
}

#[test]
fn tagged_template_query_write_is_unanalyzable() {
    let options = EmbeddedSqlOptions::configured("@example/db", &["pool".into()]);
    assert_sites(
        "review-imported-pool-indirect-write-tagged.ts",
        &options,
        &[site(
            9,
            "pool.query(\"SELECT id FROM users WHERE x = 1\")",
            None,
        )],
    );
}

#[test]
fn proxy_target_query_write_is_unanalyzable() {
    let options = EmbeddedSqlOptions::configured("@example/db", &["pool".into()]);
    assert_sites(
        "review-imported-pool-indirect-write-proxy.ts",
        &options,
        &[site(
            5,
            "pool.query(\"SELECT id FROM users WHERE x = 1\")",
            None,
        )],
    );
}

#[test]
fn member_chain_assign_query_write_is_unanalyzable() {
    let options = EmbeddedSqlOptions::configured("@example/db", &["pool".into()]);
    assert_sites(
        "review-imported-pool-indirect-write-member-chain.ts",
        &options,
        &[site(
            8,
            "pool.query(\"SELECT id FROM users WHERE x = 1\")",
            None,
        )],
    );
}

#[test]
fn imported_constructor_does_not_downgrade_executor_calls() {
    let options = EmbeddedSqlOptions::configured("@example/db", &["pool".into()]);
    assert_sites(
        "review-imported-pool-indirect-write-new-import.ts",
        &options,
        &[site(
            6,
            "pool.query(\"SELECT id FROM users WHERE x = 1\")",
            Some("SELECT id FROM users WHERE x = 1"),
        )],
    );
}

#[test]
fn imported_tag_does_not_downgrade_executor_calls() {
    let options = EmbeddedSqlOptions::configured("@example/db", &["pool".into()]);
    assert_sites(
        "review-imported-pool-indirect-write-tagged-import.ts",
        &options,
        &[site(
            6,
            "pool.query(\"SELECT id FROM users WHERE x = 1\")",
            Some("SELECT id FROM users WHERE x = 1"),
        )],
    );
}
