use super::tests_kafka_ts::scan;
use crate::codebase::lang_frontends::KafkaAbstainReason;

#[test]
fn typescript_kafka_abstains_on_undecided_receivers_even_without_imports() {
    let facts = scan("typescript/nest-undecided-no-imports.ts");
    assert!(facts.produces.is_empty(), "{:?}", facts.produces);
    assert!(facts.consumes.is_empty(), "{:?}", facts.consumes);
    let unknown: Vec<_> = facts
        .unanalyzable
        .iter()
        .map(|(_, t, r)| (t.as_str(), *r))
        .collect();
    assert_eq!(
        unknown,
        vec![
            ("order.untyped_param", KafkaAbstainReason::Receiver),
            ("order.any_param", KafkaAbstainReason::Receiver),
            ("order.unknown_param", KafkaAbstainReason::Receiver),
            ("order.held_untyped", KafkaAbstainReason::Receiver),
        ]
    );
}

#[test]
fn typescript_kafka_handles_spread_safety_and_extra_topic_shapes() {
    let facts = scan("typescript/nest-spreads-and-shapes.ts");
    assert_eq!(
        facts.produces,
        vec![
            "order.after_nested",
            "order.factory_safe_spread",
            "order.factory_spread_kafka",
            "order.quoted",
            "order.safe_and",
            "order.safe_cond",
        ]
    );
    assert_eq!(
        facts.consumes,
        vec!["order.sub_nested", "order.sub_quoted", "order.sub_safe"]
    );
    let unknown: Vec<_> = facts
        .unanalyzable
        .iter()
        .map(|(_, t, r)| (t.as_str(), *r))
        .collect();
    assert_eq!(
        unknown,
        vec![
            ("order.unsafe_spread", KafkaAbstainReason::TopicSpread),
            ("order.factory_tcp_spread", KafkaAbstainReason::Receiver),
            ("order.factory_kafka_spread", KafkaAbstainReason::Receiver),
        ]
    );
    let unknown_sub: Vec<_> = facts
        .unanalyzable_consumes
        .iter()
        .map(|(_, t)| t.as_str())
        .collect();
    assert_eq!(unknown_sub, vec!["order.sub_unsafe"]);
}

#[test]
fn typescript_kafka_for_plan_gates_on_queue_glob() {
    use crate::codebase::lang_frontends::kafka_ts::KafkaTsFacts;
    use crate::codebase::ts_source::facts::{TsFactContext, TsFactPlan};
    use std::path::Path;
    use std::sync::Arc;
    let root = Path::new("/repo");
    let config: crate::config::v2::NoMistakesConfig = serde_yaml::from_str(
        "projects:\n  api:\n    root: .\n    queues:\n      enqueues: ['src/api/**']\n",
    )
    .unwrap();
    let mut ctx = TsFactContext::new(root);
    ctx.kafka_ts_glob = crate::codebase::lang_frontends::kafka_ts_glob_from_v2(&config);
    let src = "export const x = 1;";
    let arc: Arc<str> = Arc::from(src);
    let plan = TsFactPlan {
        kafka_ts: true,
        ..Default::default()
    };
    crate::ast::with_recovered_program_status_observed(
        Path::new("a.ts"),
        arc,
        || {},
        |p, _, _, _| {
            assert!(crate::codebase::lang_frontends::kafka_ts::for_plan(
                TsFactPlan::default(),
                &ctx,
                Path::new("/repo/src/api/a.ts"),
                src,
                p,
                None
            )
            .is_none());
            assert!(crate::codebase::lang_frontends::kafka_ts::for_plan(
                plan,
                &ctx,
                Path::new("/repo/src/other/a.ts"),
                src,
                p,
                None
            )
            .is_none());
            assert_eq!(
                crate::codebase::lang_frontends::kafka_ts::for_plan(
                    plan,
                    &ctx,
                    Path::new("/repo/src/api/a.ts"),
                    src,
                    p,
                    None
                ),
                Some(KafkaTsFacts::default())
            );
        },
    )
    .unwrap();
}

#[test]
fn typescript_kafka_keeps_registry_and_record_undecided_but_skips_http() {
    let facts = scan("typescript/nest-send-chains.ts");
    assert!(facts.produces.is_empty());
    assert_eq!(
        facts.unanalyzable,
        [
            (2, "orders".into(), KafkaAbstainReason::Receiver),
            (3, "payments".into(), KafkaAbstainReason::Receiver),
            (9, "events".into(), KafkaAbstainReason::Receiver),
            (10, "audit".into(), KafkaAbstainReason::Receiver),
            (11, "alerts".into(), KafkaAbstainReason::Receiver),
        ]
    );
}

#[test]
fn typescript_kafka_checks_reply_chain_root_imports() {
    let facts = scan("typescript/replies/producer.ts");
    assert!(facts.produces.is_empty());
    assert_eq!(
        facts.unanalyzable,
        vec![
            (8, "broker".into(), KafkaAbstainReason::Receiver),
            (17, "shadow".into(), KafkaAbstainReason::Receiver),
        ]
    );
}
