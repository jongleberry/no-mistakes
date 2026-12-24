use super::check_json_snapshot::{assert_saved_fixture, rules_path};

#[test]
fn postgres_key_column_types_check_json_snapshot() {
    let rule = "postgres-key-column-types";
    // Output cases formerly asserted by the rule unit tests.
    let cases = [
        // must not contain currencies_code_key, partitioned_orders_2025, order_flags, or audit_log
        ("every_bad_key", "mixed", "broad.yml"),
        // partitioned_leaf_external_fkey and text column external_id must remain
        (
            "partition_leaf_fk",
            "fail-local-partition-fk",
            "uuid-migrations.yml",
        ),
        // early_menus, late_menus_a, and attached_menus have a copy of the key of menus
        (
            "partition_primary_key",
            "partition-primary-key",
            "uuid-migrations.yml",
        ),
        // messages must not contain "primary key uses"
        ("primary_keys_off", "mixed", "primary-off.yml"),
        // orders_natural_pkey must remain; messages must not contain foreign key uses
        ("foreign_keys_off_uuid", "mixed", "foreign-off-uuid.yml"),
        // character varying column locale must remain; messages must not contain foreign key uses
        (
            "foreign_keys_off_varchar",
            "mixed",
            "foreign-off-varchar.yml",
        ),
        // order_flags_pkey and order_id_domain must remain; the order_id_domain finding must not contain "string"
        ("enum_off_and_domains", "mixed", "uuid-migrations.yml"),
        (
            "cross_schema_enum_allowed",
            "cross-schema-enum",
            "enum-on.yml",
        ),
        // external_enum_keys_pkey must remain
        (
            "cross_schema_enum_rejected",
            "cross-schema-enum",
            "uuid.yml",
        ),
        // domain_priority_keys_pkey must remain
        (
            "external_enum_local_domain",
            "external-enum-shadow",
            "enum-on.yml",
        ),
        (
            "selected_schema_enum",
            "selected-schema-enum",
            "enum-on.yml",
        ),
        // must not contain locale_keys.locale_keys_pkey
        ("typmod_allowed_exactly", "mixed", "typmod-allowed.yml"),
        // custom(12, custom(foo), and numeric(10,2) must remain
        ("display_type_stripping", "display-types", "uuid.yml"),
        // every message must end with review this key
        ("custom_rule_message", "mixed", "review-message.yml"),
        ("include_skips_catalog", "mixed", "include-migrations.yml"),
    ]
    .map(|(label, fixture, config)| {
        (
            label,
            rules_path(rule, "fixture", fixture),
            rules_path(rule, "configs", config),
        )
    });
    assert_saved_fixture("postgres_key_column_types", &cases);
}

#[test]
fn replay_external_schema_check_json_snapshot() {
    let fixture = rules_path("postgres-key-column-types", "fixture", "external-schema");
    let cases = [
        ("undeclared_types", ".no-mistakes.yml"),
        ("unknown_primary_storage", "storage_pk.yml"),
        ("schema_independent_exclusion", "trigger_all.yml"),
        ("schema_independent_with_writer", "trigger_writer.yml"),
        ("recovered_function_name", "trigger_naming.yml"),
        ("declared_types", "declared.yml"),
        ("do_block_trigger_function", "trigger.yml"),
        ("altered_types", "altered.yml"),
        ("observed_types_and_comments", "observed.yml"),
        ("scoped_observed_enum", "observed_scoped.yml"),
        ("observed_enum_naming", "observed_enum_naming.yml"),
        ("scoped_enum_identity", "scoped_enum_identity.yml"),
        ("unscoped_enum_identity", "unscoped_enum_identity.yml"),
        ("scoped_exact_enum_allowance", "observed_exact_enum.yml"),
        (
            "explicit_comments_and_patterned_properties",
            "known_properties.yml",
        ),
        ("observed_comments_after_removal", "observed_comments.yml"),
        ("qualified_type_drift", "qualified_drift.yml"),
        ("builtin_type_drift", "builtin_type_drift.yml"),
        ("generated_array_name", "generated_array.yml"),
        ("out_of_scope_trigger_body", "unresolved_trigger.yml"),
        (
            "excluded_out_of_scope_trigger_body",
            "trigger_exclusion.yml",
        ),
        (
            "mixed_trigger_body_exclusions",
            "trigger_exclusion_mixed.yml",
        ),
        (
            "ambiguous_trigger_body_exclusions",
            "trigger_exclusion_schemaless.yml",
        ),
        ("unresolved_non_key_column", "key_unresolved_non_key.yml"),
        (
            "plural_audit_with_unresolved_type",
            "plural_unresolved_column.yml",
        ),
        (
            "relational_storage_unresolved_enum",
            "relational_unresolved.yml",
        ),
        (
            "relational_storage_declared_enum",
            "relational_declared.yml",
        ),
        ("explicit_unresolved_array", "explicit_unresolved_array.yml"),
        ("unrelated_type_allowances", "unrelated_type_allowances.yml"),
        (
            "plural_audit_with_uncertain_enum",
            "plural_uncertain_enum.yml",
        ),
        ("unresolved_key_allowance", "unresolved_key_allowance.yml"),
        ("bare_catalog_type", "bare_catalog.yml"),
        ("qualified_catalog_type", "qualified_catalog.yml"),
        ("scoped_domain_shadow", "scoped_domain_shadow.yml"),
        ("unscoped_domain_shadow", "unscoped_domain_shadow.yml"),
        (
            "unscoped_domain_shadow_enum_allowance",
            "unscoped_domain_shadow_enum_allowance.yml",
        ),
        (
            "schemaless_qualified_enum_allowance",
            "schemaless_qualified_enum_allowance.yml",
        ),
        ("array_unrelated", "array_unrelated.yml"),
        ("array_spellings", "array_spellings.yml"),
        ("array_generated_allow", "array_generated_allow.yml"),
        ("array_enum_allow", "array_enum_allow.yml"),
        ("array_element_allow", "array_element_allow.yml"),
        ("array_explicit_allow", "array_explicit_allow.yml"),
        ("array_allowances", "array_allowances.yml"),
        ("column_naming_evidence", "column_naming_evidence.yml"),
        ("cascaded_domain_shadow", "cascaded_domain.yml"),
        ("required_comments_selection", "comment_selection.yml"),
    ]
    .map(|(label, config)| (label, fixture.clone(), fixture.join(config)));
    assert_saved_fixture("postgres_external_schema", &cases);
}

fn output_in_format(config: &str, format: &str) -> std::process::Output {
    let fixture = rules_path("postgres-key-column-types", "fixture", "external-schema");
    std::process::Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
        .args(["check", "--root"])
        .arg(&fixture)
        .arg("--config")
        .arg(fixture.join(config))
        .args(["--format", format, "--lock-timeout", "0"])
        .output()
        .unwrap()
}

#[test]
fn postgres_type_warning_path_is_safe_in_both_output_streams() {
    for format in ["json", "yml"] {
        let output = output_in_format("warning_path.yml", format);
        assert!(output.status.success(), "{output:?}");
        let stderr = String::from_utf8(output.stderr).unwrap();
        let warning = stderr
            .lines()
            .find(|line| line.starts_with("postgres-key-column-types "))
            .expect("unresolved type warning");
        assert!(
            warning.contains(r"migrations/note\u{7f}\u{85}\u{2028}\u{23}#[types.sql:1"),
            "{stderr}"
        );
        assert!(!stderr.contains("##["), "{stderr}");
        assert!(!stderr.contains('\u{2028}'), "{stderr}");

        let stdout = String::from_utf8(output.stdout).unwrap();
        assert!(!stdout.contains("##["), "{stdout}");
        assert!(
            !stdout.contains(['\u{7f}', '\u{85}', '\u{2028}']),
            "{stdout}"
        );
        let report: serde_json::Value = if format == "json" {
            serde_json::from_str(&stdout).unwrap()
        } else {
            serde_yaml::from_str(&stdout).unwrap()
        };
        let warning = report["warnings"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(serde_json::Value::as_str)
            .find(|warning| warning.starts_with("postgres-key-column-types "))
            .expect("JSON unresolved type warning");
        assert!(
            warning.contains("migrations/note\u{7f}\u{85}\u{2028}##[types.sql:1"),
            "{warning}"
        );
    }
}

#[test]
fn postgres_trigger_finding_escapes_workflow_markers_in_text_output() {
    for (format, marker) in [
        ("human", r"audit\u{23}#[fixture]"),
        ("md", r"audit\\u{23}\#\[fixture\]"),
    ] {
        let output = output_in_format("trigger_output.yml", format);
        assert_eq!(output.status.code(), Some(1), "{output:?}");
        let stdout = String::from_utf8(output.stdout).unwrap();
        assert!(stdout.contains(marker), "{stdout}");
        assert!(!stdout.contains("##["), "{stdout}");
    }
}
