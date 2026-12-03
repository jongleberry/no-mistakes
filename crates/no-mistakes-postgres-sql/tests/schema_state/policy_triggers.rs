use super::{fixture_dir, load_sql_files, SchemaState};
use no_mistakes_postgres_sql::{
    CategoryCoverage, SchemaCoverageCategory as Cat, SchemaPolicyCommand, SchemaTriggerMode as Mode,
};

#[path = "trigger_arguments.rs"]
mod trigger_arguments;

#[test]
fn cross_table_cascade_withholds_only_policies_with_matching_dependencies() {
    let state = replay(&["10_cross_table_policies.sql"]);
    for name in ["policy_guarded", "policy_after_drop"] {
        let relation = state.relation("public", name).unwrap();
        assert!(!relation.coverage.rls.is_proven(), "{name}");
        assert!(relation.coverage.constraints.is_proven(), "{name}");
    }
    let unaffected = state.relation("public", "policy_unrelated").unwrap();
    assert!(unaffected.coverage.rls.is_proven());
    assert!(unaffected.policies.contains_key("unrelated_policy"));
}

fn replay(files: &[&str]) -> SchemaState {
    let loaded = load_sql_files(&fixture_dir("ddl-policy-triggers"), files);
    let refs: Vec<_> = loaded
        .iter()
        .map(|(name, facts)| (name.as_str(), facts))
        .collect();
    SchemaState::from_named_files(&refs)
}

#[test]
fn alter_policy_preserves_command_and_comment_and_updates_expression_asts() {
    let state = replay(&["01_policy_options.sql"]);
    assert!(state.opaque_statements.is_empty());
    let table = state.relation("public", "records").unwrap();
    assert!(table.coverage.all_proven());
    assert!(table.row_security_enabled);
    assert!(!table.policies.contains_key("editable"));
    let policy = &table.policies["edit_allowed"];
    assert_eq!(policy.command, SchemaPolicyCommand::Update);
    assert!(!policy.permissive);
    assert_eq!(policy.roles, ["CURRENT_USER"]);
    assert_eq!(policy.using.as_deref(), Some("\"Current score\" > 0"));
    assert_eq!(policy.with_check.as_deref(), Some("can_write IS TRUE"));
    assert_eq!(
        policy.comment.as_deref(),
        Some("Policy follows the renamed field")
    );
    assert_eq!(policy.provenance.line, 3);
    assert_eq!(
        table.policies["insert_allowed"].command,
        SchemaPolicyCommand::Insert
    );
    assert_eq!(
        table.policies["delete_allowed"].command,
        SchemaPolicyCommand::Delete
    );

    let reset = replay(&["01_policy_options.sql", "17_reset_policy_roles.sql"]);
    let reset_policy = &reset.relation("public", "records").unwrap().policies["edit_allowed"];
    assert_eq!(reset_policy.roles, ["PUBLIC"]);
    assert_eq!(reset_policy.using, policy.using);
    assert_eq!(reset_policy.with_check, policy.with_check);
}

#[test]
fn column_changes_withhold_policy_queries_and_remove_proven_local_dependents() {
    let state = replay(&["02_policy_subqueries.sql"]);
    assert!(state.opaque_statements.is_empty());
    for (name, line) in [("renamed", 9), ("reduced", 10)] {
        let relation = state.relation("public", name).unwrap();
        assert!(matches!(
            relation.coverage.rls,
            CategoryCoverage::Unknown { ref file, line: at, .. }
                if file == "02_policy_subqueries.sql" && at == line
        ));
        for category in Cat::ALL
            .into_iter()
            .filter(|category| *category != Cat::Rls)
        {
            assert!(
                relation.coverage.category(category).is_proven(),
                "{name}.{category:?}"
            );
        }
    }
    let renamed = state.relation("public", "renamed").unwrap();
    assert_eq!(renamed.columns[0].name, "new_score");
    assert!(renamed.policies["rename_query"]
        .using
        .as_deref()
        .unwrap()
        .contains("EXISTS"));
    let reduced = state.relation("public", "reduced").unwrap();
    assert_eq!(reduced.policies.len(), 1);
    assert!(reduced.policies["drop_query"]
        .with_check
        .as_deref()
        .unwrap()
        .contains("EXISTS"));
}

#[test]
fn replacing_a_row_trigger_with_a_statement_trigger_preserves_descendant_modes() {
    const TREE: &str = "03_trigger_tree.sql";
    const REPLACE: &str = "04_replace_trigger.sql";
    let initial = replay(&[TREE]);
    assert!(initial.opaque_statements.is_empty());
    let root = initial.relation("public", "event_root").unwrap();
    assert_eq!(root.triggers["user"].mode, Mode::Disabled);
    assert_eq!(root.triggers["all"].mode, Mode::Disabled);
    assert!(root.triggers["user"].definition.contains("UPDATE OF score"));
    assert!(root.triggers["user"].definition.contains("'only, yes'"));
    assert!(root.triggers["user"].definition.contains("'O''Reilly'"));
    let leaf = initial.relation("public", "event_leaf").unwrap();
    assert_eq!(leaf.triggers["user"].mode, Mode::Disabled);
    assert_eq!(leaf.triggers["all"].mode, Mode::Origin);

    let replaced = replay(&[TREE, REPLACE]);
    assert!(replaced.opaque_statements.is_empty());
    let root = replaced.relation("public", "event_root").unwrap();
    let parent = &root.triggers["user"];
    assert!(!parent.row_level);
    assert_eq!(parent.mode, Mode::Always);
    assert_eq!(parent.comment.as_deref(), Some("Audits changed rows"));
    let leaf = replaced.relation("public", "event_leaf").unwrap();
    let old_clone = &leaf.triggers["user"];
    assert!(old_clone.row_level);
    assert_eq!(old_clone.mode, Mode::Disabled);
    assert_eq!(
        old_clone.inherited_from,
        Some(("public".into(), "event_middle".into()))
    );
    assert_eq!(root.triggers["all"].mode, Mode::Origin);
}

#[test]
fn dropping_replaced_trigger_removes_its_old_row_clones_but_keeps_independent_clones() {
    let state = replay(&[
        "03_trigger_tree.sql",
        "04_replace_trigger.sql",
        "05_drop_trigger.sql",
    ]);
    assert!(state.opaque_statements.is_empty());
    assert!(state
        .relation("public", "event_root")
        .unwrap()
        .triggers
        .is_empty());
    let middle = state.relation("public", "event_middle").unwrap();
    assert_eq!(middle.triggers.len(), 1);
    assert!(middle.triggers["all"].row_level);
    assert_eq!(middle.triggers["all"].inherited_from, None);
    let leaf = state.relation("public", "event_leaf").unwrap();
    assert_eq!(leaf.triggers.len(), 1);
    assert_eq!(
        leaf.triggers["all"].inherited_from,
        Some(("public".into(), "event_middle".into()))
    );
}

#[test]
fn trigger_update_columns_follow_renames_and_cascading_drops_remove_conditions() {
    const CREATE: &str = "06_trigger_columns.sql";
    let before = replay(&[CREATE]);
    let input = before.relation("public", "input").unwrap();
    assert!(input.coverage.all_proven());
    assert_eq!(input.triggers.len(), 3);
    assert!(input.triggers["update_score"]
        .definition
        .contains("UPDATE OF \"Current score\""));
    assert_eq!(
        input.triggers["with_reference"].referenced_table,
        Some(("public".into(), "trigger_reference".into()))
    );
    let after = replay(&[CREATE, "07_drop_trigger_columns.sql"]);
    assert!(after.opaque_statements.is_empty());
    let input = after.relation("public", "input").unwrap();
    assert!(input.coverage.all_proven());
    assert_eq!(
        input
            .triggers
            .keys()
            .map(String::as_str)
            .collect::<Vec<_>>(),
        ["with_reference"]
    );
}

#[test]
fn temporary_policies_and_triggers_do_not_leak_to_persistent_relations() {
    let state = replay(&["08_temporary_objects.sql"]);
    assert!(state.opaque_statements.is_empty());
    let relation = state.relation("public", "work").unwrap();
    assert!(relation.coverage.all_proven());
    assert_eq!(
        relation
            .triggers
            .keys()
            .map(String::as_str)
            .collect::<Vec<_>>(),
        ["durable_trigger"]
    );
    assert_eq!(
        relation
            .policies
            .keys()
            .map(String::as_str)
            .collect::<Vec<_>>(),
        ["durable_policy"]
    );
    assert!(state.relation("pg_temp", "work").is_none());
    assert!(state.relation("pg_temp", "another_work").is_none());
}

#[test]
fn unknown_constraint_trigger_reference_withholds_only_target_triggers() {
    let state = replay(&["09_external_trigger_relation.sql"]);
    assert_eq!(state.opaque_statements.len(), 1);
    assert_eq!(
        state.opaque_statements[0].target,
        Some(("public".into(), "changed".into()))
    );
    let changed = state.relation("public", "changed").unwrap();
    assert!(changed.triggers.is_empty());
    assert!(!changed.coverage.triggers.is_proven());
    assert!(changed.coverage.rls.is_proven());
    assert!(state
        .relation("public", "untouched")
        .unwrap()
        .coverage
        .all_proven());
}
