use super::check_json_snapshot::{assert_saved_fixture, rules_path};
#[cfg(unix)]
use super::saved_fixture;

#[test]
fn postgres_redundant_index_repeated_definitions_check_json_snapshot() {
    let rule = "postgres-redundant-index";
    assert_saved_fixture(
        "postgres_redundant_index_repeated_definitions",
        &[(
            "repeated_definitions",
            rules_path(rule, "fixture", "repeated-definitions"),
            rules_path(rule, "configs", "repeated-definitions.yml"),
        )],
    );
}

#[test]
fn postgres_redundant_index_quoted_allow_list_identity_check_json_snapshot() {
    let root = rules_path(
        "postgres-redundant-index",
        "fixture",
        "quoted-allow-list-identity",
    );
    assert_saved_fixture(
        "postgres_redundant_index_quoted_allow_list_identity",
        &[
            ("explicit_indexes", root.clone(), root.join(".no-mistakes.yml")),
            (
                "constraint_only_lowercase_table",
                root.clone(),
                root.join("constraint-only.yml"),
            ),
            ("quoted_index_target", root.clone(), root.join("quoted-index.yml")),
            (
                "allow_reported_index_target",
                root.clone(),
                root.join("quoted-index-allowed.yml"),
            ),
            (
                "complete_catalog_marks_removed_index_stale",
                root.clone(),
                root.join("catalog-stale.yml"),
            ),
        ],
    );
}

#[test]
fn postgres_redundant_index_check_json_snapshot() {
    let rule = "postgres-redundant-index";
    let fixture = |name: &str| rules_path(rule, "fixture", name);
    let config = |name: &str| rules_path(rule, "configs", name);
    let case = |name, root: &str, yml: &str| (name, fixture(root), config(yml));
    let one = config("migrations-001.yml");
    let pair = config("migrations-0001-0002.yml");
    let custom = config("custom-directive.yml");
    // sqlInclude lists only the migration files present in that fixture, which
    // is the file list the former run() helper passed.
    assert_saved_fixture(
        "postgres_redundant_index",
        &[
            // One finding, target events.idx_events__topic_id, message names
            // idx_events__topic_id__created_at.
            ("strict_prefix_btree", fixture("fail"), one.clone()),
            (
                "reverse_single_key_prefix",
                fixture("reverse-order"),
                one.clone(),
            ),
            ("unique_shorter_index", fixture("pass"), one.clone()),
            ("same_line_directive", fixture("allow"), one.clone()),
            ("later_drop", fixture("dropped"), pair.clone()),
            ("concurrent_drop", fixture("concurrent-drop"), pair.clone()),
            (
                "allowed_index",
                fixture("fail"),
                config("allowed-topic.yml"),
            ),
            (
                "mixed_case_allowed_indexes",
                fixture("mixed-case-allow-list"),
                config("allowed-mixed-case.yml"),
            ),
            (
                "mixed_case_allowed_indexes_main_parity",
                fixture("mixed-case-allow-list"),
                config("allowed-mixed-case-parity.yml"),
            ),
            (
                "quoted_table_allowed_indexes",
                fixture("quoted-table-allow-list"),
                config("allowed-quoted-table.yml"),
            ),
            (
                "quoted_table_primary_key_allowed_index",
                fixture("quoted-table-primary-key"),
                config("allowed-events-idx-a.yml"),
            ),
            (
                "dropped_case_variant_table_allowed_index",
                fixture("dropped-case-variant-table"),
                config("allowed-events-idx-a.yml"),
            ),
            (
                "case_variant_tables_unquoted_entry",
                fixture("case-variant-tables"),
                config("allowed-case-variant-unquoted.yml"),
            ),
            (
                "case_variant_tables_quoted_entry",
                fixture("case-variant-tables"),
                config("allowed-case-variant-quoted.yml"),
            ),
            // Some message contains "stale".
            (
                "stale_allowed_index",
                fixture("pass"),
                config("stale-never.yml"),
            ),
            ("custom_allow_directive", fixture("allow"), custom.clone()),
            ("disable_file", fixture("disable-file"), custom.clone()),
            ("disable_lines", fixture("disable-lines"), custom),
            ("schema_qualified_tables", fixture("schema"), one.clone()),
            // One finding, target public.events.idx_events__topic_id.
            case("drop_index_other_schema", "schema-drop", "migrations-001-0002.yml"),
            case("qualified_drop", "qualified-drop", "qualified-drop.yml"),
            case("qualified_drop_app_schema", "qualified-drop", "qualified-drop-app-schema.yml"),
            // The entry of the dropped index is reported as stale.
            case("qualified_drop_stale_allow", "qualified-drop", "qualified-drop-stale-allow.yml"),
            ("drop_table", fixture("dropped-table"), pair.clone()),
            // One finding: `DROP TABLE Kept` drops kept, not "Kept".
            ("drop_table_spelling", fixture("dropped-table-spelling"), pair.clone()),
            (
                "numeric_later_drop",
                fixture("numeric-order"),
                config("migrations-2-10.yml"),
            ),
            (
                "flyway_version_prefix_drop",
                fixture("flyway-order"),
                config("migrations-flyway.yml"),
            ),
            ("multiline_create_index", fixture("multiline"), one),
            (
                "earlier_drop_keeps_later_create",
                fixture("earlier-drop"),
                pair,
            ),
            (
                "predicate_string_literals",
                fixture("predicate-case"),
                config("migrations-001.yml"),
            ),
        ],
    );
}

#[test]
fn postgres_redundant_index_catalog_check_json_snapshot() {
    let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/postgres/catalog-generation/all-rules");
    let config = rules_path("postgres-redundant-index", "configs", "catalog.yml");
    assert_saved_fixture(
        "postgres_redundant_index_catalog",
        &[
            ("complete", root, config.clone()),
            (
                "view_without_tables_and_legacy_collation_keys",
                rules_path(
                    "postgres-redundant-index",
                    "fixture",
                    "catalog-view-locations",
                ),
                config,
            ),
            (
                "partition_indexes_and_unparseable_predicate",
                rules_path(
                    "postgres-redundant-index",
                    "fixture",
                    "catalog-partition-indexes",
                ),
                rules_path(
                    "postgres-redundant-index",
                    "configs",
                    "catalog-partition-indexes.yml",
                ),
            ),
            (
                "allowed_attachment_status_diagnostic",
                rules_path(
                    "postgres-redundant-index",
                    "fixture",
                    "catalog-partition-indexes",
                ),
                rules_path(
                    "postgres-redundant-index",
                    "configs",
                    "catalog-partition-indexes-allowed-attachment.yml",
                ),
            ),
            (
                "scalar_modifier",
                rules_path(
                    "postgres-redundant-index",
                    "fixture",
                    "catalog-scalar-modifier",
                ),
                rules_path(
                    "postgres-redundant-index",
                    "configs",
                    "catalog-with-unparseable-migration.yml",
                ),
            ),
        ],
    );
}

#[test]
fn postgres_redundant_index_catalog_application_check_json_snapshot() {
    let rule = "postgres-redundant-index";
    let scalar = rules_path(rule, "fixture", "catalog-scalar-modifier");
    assert_saved_fixture(
        "postgres_redundant_index_catalog_applications",
        &[
            (
                "excluded",
                scalar.clone(),
                rules_path(rule, "configs", "catalog-excluded.yml"),
            ),
            (
                "reused",
                scalar,
                rules_path(rule, "configs", "catalog-reused.yml"),
            ),
            (
                "ordering_only",
                rules_path(rule, "fixture", "catalog-ordering-only"),
                rules_path(rule, "configs", "catalog.yml"),
            ),
        ],
    );
}

#[test]
fn postgres_redundant_index_catalog_opt_in_check_json_snapshot() {
    let rule = "postgres-redundant-index";
    let fixture = rules_path(rule, "fixture", "project-catalog");
    assert_saved_fixture(
        "postgres_redundant_index_catalog_opt_in",
        &[
            (
                "project_catalog_without_opt_in",
                fixture.clone(),
                rules_path(rule, "configs", "project-catalog.yml"),
            ),
            (
                "project_catalog_with_unresolved_migrations",
                fixture,
                rules_path(rule, "configs", "project-catalog-opt-in.yml"),
            ),
            (
                "sql_file_mode_ignores_stale_catalog_path",
                rules_path(rule, "fixture", "stale-catalog-path"),
                rules_path(rule, "configs", "project-stale-catalog-path.yml"),
            ),
        ],
    );
}

#[test]
fn postgres_redundant_index_narrower_partial_twins_check_json_snapshot() {
    let rule = "postgres-redundant-index";
    let root = rules_path(rule, "fixture", "narrower-partial-twins");
    assert_saved_fixture(
        "postgres_redundant_index_narrower_partial_twins",
        &[
            (
                "narrower",
                root.clone(),
                rules_path(rule, "configs", "narrower-partial-twins.yml"),
            ),
            (
                "default_sql_scope",
                root.clone(),
                rules_path(rule, "configs", "narrower-partial-twins-default-scope.yml"),
            ),
            (
                "excluded_catalog_skips_creator_scan",
                root,
                rules_path(
                    rule,
                    "configs",
                    "narrower-partial-twins-excluded-catalog.yml",
                ),
            ),
        ],
    );
}

#[cfg(unix)]
#[test]
fn postgres_redundant_index_unreadable_creator_check_json_snapshot() {
    let rule = "postgres-redundant-index";
    let fixture =
        saved_fixture::materialize_path(&rules_path(rule, "fixture", "narrower-partial-twins"));
    let root = fixture.path();
    use std::os::unix::fs::PermissionsExt;
    let unreadable = root.join("unreadable.sql");
    std::fs::rename(root.join("unreadable.fixture"), &unreadable).unwrap();
    std::fs::set_permissions(&unreadable, std::fs::Permissions::from_mode(0o000)).unwrap();
    if std::fs::read(&unreadable).is_ok() {
        eprintln!(
            "skipping postgres_redundant_index_unreadable_creator: mode 0o000 is still readable (running as root or a filesystem that ignores mode bits), so the unreadable-creator path cannot be exercised here"
        );
        return;
    }
    let report = super::check_json_snapshot::assert_saved_fixture_report(
        "postgres_redundant_index_unreadable_creator",
        &[(
            "unreadable_creator",
            root.to_path_buf(),
            rules_path(rule, "configs", "narrower-partial-twins-default-scope.yml"),
        )],
        &[],
        &[],
    );
    let findings = report["unreadable_creator"]["report"]["rules"]
        .as_array()
        .unwrap();
    assert!(findings
        .iter()
        .any(|finding| finding["file"] == "unreadable.sql"
            && finding["target"] == "unanalyzable"
            && finding["message"]
                .as_str()
                .is_some_and(|message| message.contains("cannot read source"))));
}

#[test]
fn postgres_redundant_index_repeated_after_alter_check_json_snapshot() {
    let root = rules_path(
        "postgres-redundant-index",
        "fixture",
        "repeated-after-alter",
    );
    let report = super::check_json_snapshot::assert_saved_fixture_report(
        "postgres_redundant_index_repeated_after_alter",
        &[("alter", root.clone(), root.join(".no-mistakes.yml"))],
        &[],
        &[],
    );
    let findings = report["alter"]["report"]["rules"].as_array().unwrap();
    assert_eq!(findings.len(), 4);
    let messages: Vec<_> = findings
        .iter()
        .map(|finding| finding["message"].as_str().unwrap())
        .collect();
    for identity in [
        "items_keep_idx",
        "items_id_idx",
        "item_count",
        "unrelated_removed_idx",
    ] {
        assert!(
            messages.iter().any(|message| message.contains(identity)),
            "{messages:?}"
        );
    }
    assert!(messages.iter().all(
        |message| !message.contains("items_old_idx") && !message.contains("child_removed_idx")
    ));
}

#[test]
fn postgres_redundant_index_repeated_relationships_and_barriers() {
    let fixture = |name| {
        let root = rules_path("postgres-redundant-index", "fixture", name);
        let config = root.join(".no-mistakes.yml");
        (name, root, config)
    };
    let report = super::check_json_snapshot::assert_saved_fixture_report(
        "postgres_redundant_index_relationships_and_barriers",
        &[
            fixture("repeated-partition-and-inheritance"),
            fixture("repeated-opaque-search-path"),
            fixture("repeated-transactional-inheritance"),
            (
                "definition-projection-boundaries",
                rules_path(
                    "postgres-redundant-index",
                    "fixture",
                    "definition-projection-boundaries",
                ),
                rules_path(
                    "postgres-redundant-index",
                    "configs",
                    "definition-projection-boundaries.yml",
                ),
            ),
        ],
        &[],
        &[],
    );
    let lines = |case: &str| {
        let mut lines = report[case]["report"]["rules"]
            .as_array()
            .unwrap()
            .iter()
            .map(|finding| {
                (
                    finding["file"].as_str().unwrap(),
                    finding["line"].as_u64().unwrap(),
                )
            })
            .collect::<Vec<_>>();
        lines.sort_unstable();
        lines
    };
    assert_eq!(
        lines("repeated-transactional-inheritance"),
        // `opaque_child` inherits an unqualified parent while the path is unknown, so its
        // ancestry is unknown and the parent column drop forgets its index.
        [("migrations/0002.sql", 5), ("migrations/0002.sql", 8)]
    );
    assert_eq!(
        lines("repeated-partition-and-inheritance"),
        [
            ("migrations/0002.sql", 8),
            ("migrations/0002.sql", 9),
            ("migrations/0002.sql", 13),
            ("migrations/0002.sql", 15)
        ]
    );
    assert!(lines("definition-projection-boundaries").is_empty());
    assert_eq!(
        lines("repeated-opaque-search-path"),
        [
            ("migrations/0005.sql", 1),
            ("migrations/0006.sql", 1),
            ("migrations/0008.sql", 1),
            ("migrations/0013.sql", 1),
            // The executable DO block in 0014.sql may change search_path, so 0015-0016
            // stay suspended until 0019.sql resets it.
            ("migrations/0018.sql", 2),
            ("migrations/0020.sql", 1),
        ]
    );
}

#[test]
fn postgres_redundant_index_repeated_migration_shapes_check_json_snapshot() {
    let fixtures = [
        "repeated-alter-table-index-rename",
        "repeated-incomplete-inheritance",
        "repeated-incomplete-rollback",
    ]
    .map(|name| {
        let root = rules_path("postgres-redundant-index", "fixture", name);
        let config = root.join(".no-mistakes.yml");
        (name, root, config)
    });
    super::check_json_snapshot::assert_saved_fixture_report(
        "postgres_redundant_index_repeated_migration_shapes",
        &fixtures,
        &[],
        &[],
    );
}

#[test]
fn postgres_redundant_index_filesystem_runner_uses_only_selected_migrations() {
    use no_mistakes::codebase::rules::run_filesystem_rules_with_files;

    let root = rules_path(
        "postgres-redundant-index",
        "fixture",
        "repeated-partition-and-inheritance",
    );
    let config = root.join(".no-mistakes.yml");
    let setup = root.join("migrations/0001.sql");
    let check = root.join("migrations/0002.sql");
    let findings =
        run_filesystem_rules_with_files(&root, Some(&config), &[check.clone(), setup]).unwrap();
    let mut lines: Vec<_> = findings
        .iter()
        .map(|rule| (rule.file.as_str(), rule.line))
        .collect();
    lines.sort_unstable();
    assert_eq!(
        lines,
        [
            ("migrations/0002.sql", 8),
            ("migrations/0002.sql", 9),
            ("migrations/0002.sql", 13),
            ("migrations/0002.sql", 15),
        ]
    );
    let single = run_filesystem_rules_with_files(&root, Some(&config), &[check]).unwrap();
    assert!(single.is_empty(), "{single:?}");
}
