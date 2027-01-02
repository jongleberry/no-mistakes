use crate::embedded::{
    site_identity::Invocations, EmbeddedSqlCall, EmbeddedSqlFileFacts, EmbeddedSqlVariant,
};
use crate::embedded_dml::CallFactInputs;

fn file() -> EmbeddedSqlFileFacts {
    EmbeddedSqlFileFacts {
        path: "src/report.ts".into(),
        calls: vec![EmbeddedSqlCall {
            variants: vec![EmbeddedSqlVariant {
                sql_text: "SELECT 1".to_owned(),
                sql_source_offsets: Default::default(),
                invocations: Default::default(),
                line: 1,
                sql_source_positions: Vec::new(),
                recovered_placeholder_positions: Vec::new(),
                append_sites: Vec::new(),
                first_append_offset: None,
                lookup_disjoint: false,
                variants_truncated: false,
                poisoned_member: false,
                poisoned_member_position: None,
                closed_domain: false,
                type_annotation: false,
            }],
            ..Default::default()
        }],
        call_spans: vec![(0, 9)],
        ..Default::default()
    }
}

#[test]
fn inputs_differ_when_any_fact_the_projection_reads_differs() {
    let original = file();
    let same = |other: &EmbeddedSqlFileFacts| {
        CallFactInputs::from(&original) == CallFactInputs::from(other)
    };
    assert!(same(&file()));
    let changes: [fn(&mut EmbeddedSqlFileFacts); 5] = [
        |file| file.path = "src/other.ts".into(),
        |file| file.call_spans = vec![(1, 9)],
        |file| drop(file.imported_call_lines.insert((0, 9), vec![4])),
        |file| file.calls[0].line = 7,
        |file| {
            let mut invocations = Invocations::default();
            invocations.record(8, 42);
            file.calls[0].variants[0].invocations = invocations;
        },
    ];
    for (index, change) in changes.iter().enumerate() {
        let mut other = file();
        change(&mut other);
        assert!(!same(&other), "change {index}");
    }
    let mut unread = file();
    unread.postgres_rule_ids = vec!["postgres-no-offset".to_owned()];
    assert!(same(&unread));
}
