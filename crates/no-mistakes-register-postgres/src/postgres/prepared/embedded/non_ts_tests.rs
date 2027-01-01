use super::non_ts::NonTsCalls;
use no_mistakes_postgres_engine::{
    EmbeddedSqlCall, EmbeddedSqlOptions, EmbeddedSqlReceiverEvidence, EmbeddedSqlSyntaxNames,
};

fn call(line: u32, evidence: Option<EmbeddedSqlReceiverEvidence>) -> EmbeddedSqlCall {
    EmbeddedSqlCall {
        line,
        callee: "query".to_owned(),
        unproven_receiver_evidence: evidence,
        ..Default::default()
    }
}

fn opaque_factory(name: &str) -> EmbeddedSqlReceiverEvidence {
    let mut evidence = EmbeddedSqlReceiverEvidence::factory(name);
    evidence.mark_opaque();
    evidence
}

#[test]
fn only_positively_unrelated_non_ts_receivers_are_dropped() {
    let calls = NonTsCalls::Embedded(
        vec![
            call(1, Some(EmbeddedSqlReceiverEvidence::factory("Cache"))),
            call(
                2,
                Some(EmbeddedSqlReceiverEvidence::factory(
                    "makePostgresConnection",
                )),
            ),
            call(
                3,
                Some(EmbeddedSqlReceiverEvidence::constructor_type(
                    "DatabaseClient",
                )),
            ),
            call(4, None),
            call(
                5,
                Some(EmbeddedSqlReceiverEvidence::annotated_type(
                    "UnconfiguredClient",
                )),
            ),
            call(6, Some(opaque_factory("Cache"))),
        ],
        EmbeddedSqlSyntaxNames::default(),
        Vec::new(),
    );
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

    assert_eq!(lines, vec![2, 3, 4, 5, 6]);
}

#[test]
fn receiver_evidence_uses_the_matching_option_kind() {
    let calls = NonTsCalls::Embedded(
        vec![
            call(
                1,
                Some(EmbeddedSqlReceiverEvidence::factory("MakeDatabase")),
            ),
            call(
                2,
                Some(EmbeddedSqlReceiverEvidence::constructor_type(
                    "DatabaseClient",
                )),
            ),
        ],
        EmbeddedSqlSyntaxNames::default(),
        Vec::new(),
    );
    let profile = EmbeddedSqlOptions {
        executor_names: vec!["query".to_owned()],
        executor_factory_names: vec!["DatabaseClient".to_owned()],
        executor_type_names: vec!["MakeDatabase".to_owned()],
        ..Default::default()
    };

    assert!(calls.select(&profile).is_empty());
}
