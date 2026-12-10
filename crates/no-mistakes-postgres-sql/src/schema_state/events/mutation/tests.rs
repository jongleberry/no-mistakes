use super::SqlSchemaTableMutation;
use crate::schema_state::model::SchemaCoverageCategory as Cat;
use crate::schema_state::SqlQualifiedName;

#[test]
fn drop_columns_reports_all_dependent_categories_and_cascade_fk_flag() {
    let non_cascade = SqlSchemaTableMutation::DropColumns {
        columns: vec!["email".into()],
        if_exists: true,
        cascade: false,
    };
    assert_eq!(
        non_cascade.affected_categories(),
        vec![
            Cat::Columns,
            Cat::Constraints,
            Cat::Indexes,
            Cat::Triggers,
            Cat::Rls,
        ]
    );
    assert!(!non_cascade.may_change_incoming_foreign_keys());
    assert!(non_cascade.other_relation().is_none());

    let cascade = SqlSchemaTableMutation::DropColumns {
        columns: vec!["id".into()],
        if_exists: false,
        cascade: true,
    };
    assert!(cascade.may_change_incoming_foreign_keys());
    assert_eq!(cascade.affected_categories().len(), 5);

    let attach = SqlSchemaTableMutation::AttachPartition {
        partition: SqlQualifiedName {
            schema: Some("public".into()),
            name: "p1".into(),
        },
        default: false,
        conditional: false,
    };
    assert!(attach.other_relation().is_some());
}
