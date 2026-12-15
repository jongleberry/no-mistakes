use super::{assert_sites, scoped_options, site, EmbeddedSqlOptions};

#[test]
fn passing_an_imported_executor_does_not_downgrade_its_calls() {
    let options =
        EmbeddedSqlOptions::configured("@example/db", &["pool".into(), "replacement".into()]);
    assert_sites(
        "review-imported-pool-pass.ts",
        &options,
        &[
            site(
                7,
                "pool.query('SELECT id FROM kept')",
                Some("SELECT id FROM kept"),
            ),
            site(15, "replacement.query('SELECT id FROM lost')", None),
        ],
    );
}

#[test]
fn passing_an_imported_executor_to_an_imported_helper_stays_exact() {
    let options =
        EmbeddedSqlOptions::configured("@example/db", &["pool".into(), "replacement".into()]);
    assert_sites(
        "review-imported-pool-pass-import.ts",
        &options,
        &[
            site(
                17,
                "pool.query('SELECT id FROM kept')",
                Some("SELECT id FROM kept"),
            ),
            site(28, "replacement.query('SELECT id FROM lost')", None),
        ],
    );
}

#[test]
fn namespace_alias_after_a_same_function_escape_stays_recorded() {
    assert_sites(
        "review-namespace-alias-ordered.ts",
        &scoped_options(),
        &[
            site(
                9,
                "db.query('SELECT id FROM alias_ordered')",
                Some("SELECT id FROM alias_ordered"),
            ),
            site(
                11,
                "query('SELECT id FROM destructure_ordered')",
                Some("SELECT id FROM destructure_ordered"),
            ),
        ],
    );
}

#[test]
fn namespace_alias_in_another_function_is_downgraded_not_dropped() {
    assert_sites(
        "review-namespace-alias-escaped.ts",
        &scoped_options(),
        &[
            site(13, "db.query('SELECT id FROM alias_escaped')", None),
            site(15, "query('SELECT id FROM destructure_escaped')", None),
        ],
    );
}

#[test]
fn namespace_alias_captured_before_a_later_escape_is_downgraded() {
    assert_sites(
        "review-namespace-alias-escaped-later.ts",
        &scoped_options(),
        &[
            site(8, "db.query('SELECT id FROM alias_escaped_later')", None),
            site(
                10,
                "query('SELECT id FROM destructure_escaped_later')",
                None,
            ),
        ],
    );
}

#[test]
fn namespace_alias_captured_before_a_loop_escape_is_downgraded() {
    assert_sites(
        "review-namespace-alias-escaped-loop.ts",
        &scoped_options(),
        &[site(
            8,
            "query('SELECT id FROM destructure_escaped_loop')",
            None,
        )],
    );
}

#[test]
fn two_named_import_aliases_share_one_export_origin() {
    let options =
        EmbeddedSqlOptions::configured("@example/db", &["connection".into(), "query".into()]);
    assert_sites(
        "review-imported-export-alias.ts",
        &options,
        &[
            site(
                4,
                "left.query('SELECT id FROM export_before')",
                Some("SELECT id FROM export_before"),
            ),
            site(6, "left.query('SELECT id FROM export_after')", None),
        ],
    );
}
