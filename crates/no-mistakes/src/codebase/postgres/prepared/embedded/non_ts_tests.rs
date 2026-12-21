use super::non_ts::NonTsCalls;
use no_mistakes_postgres_engine::{
    EmbeddedSqlCall, EmbeddedSqlOptions, EmbeddedSqlReceiverEvidence,
};

fn call(line: u32, evidence: Option<EmbeddedSqlReceiverEvidence>) -> EmbeddedSqlCall {
    EmbeddedSqlCall {
        line,
        callee: "query".to_owned(),
        unproven_receiver_evidence: evidence,
        ..Default::default()
    }
}

#[test]
fn unproven_non_ts_receivers_require_configured_evidence() {
    let calls = NonTsCalls::Embedded(vec![
        call(1, Some(EmbeddedSqlReceiverEvidence::factory("Cache"))),
        call(
            2,
            Some(EmbeddedSqlReceiverEvidence::factory(
                "makePostgresConnection",
            )),
        ),
        call(
            3,
            Some(EmbeddedSqlReceiverEvidence::annotated_type(
                "DatabaseClient",
            )),
        ),
        call(4, None),
    ]);
    let profile = EmbeddedSqlOptions {
        executor_names: vec!["query".to_owned()],
        executor_factory_names: vec!["makePostgresConnection".to_owned()],
        executor_type_names: vec!["DatabaseClient".to_owned()],
        ..Default::default()
    };

    let lines = calls
        .select(&profile)
        .iter()
        .map(|call| call.line)
        .collect::<Vec<_>>();

    assert_eq!(lines, vec![2, 3, 4]);
}

#[test]
fn empty_receiver_evidence_names_are_dropped() {
    let mut evidence = EmbeddedSqlReceiverEvidence::default();
    evidence.insert_factory("");
    evidence.insert_type("");

    assert!(evidence.factory_names.is_empty());
    assert!(evidence.type_names.is_empty());
}

#[test]
fn receiver_evidence_uses_the_matching_option_kind() {
    let calls = NonTsCalls::Embedded(vec![
        call(
            1,
            Some(EmbeddedSqlReceiverEvidence::factory("MakeDatabase")),
        ),
        call(
            2,
            Some(EmbeddedSqlReceiverEvidence::annotated_type(
                "DatabaseClient",
            )),
        ),
    ]);
    let profile = EmbeddedSqlOptions {
        executor_names: vec!["query".to_owned()],
        executor_factory_names: vec!["DatabaseClient".to_owned()],
        executor_type_names: vec!["MakeDatabase".to_owned()],
        ..Default::default()
    };

    assert!(calls.select(&profile).is_empty());
}
