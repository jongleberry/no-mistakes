use super::tests_kafka::source;
use crate::codebase::lang_frontends::kafka::{extract_kafka_topics_for, KafkaFile};
use std::path::Path;

fn topics(rel: &str) -> (Vec<String>, Vec<String>) {
    extract_kafka_topics_for(
        &source("kafka-languages/regressions", rel),
        KafkaFile::from_path(Path::new(rel)),
    )
}

#[test]
fn typescript_kafka_tracks_bound_kafka_receivers_and_skips_http_or_shadowed_sends() {
    let (produces, consumes) = topics("typescript/nest-receivers.ts");
    assert_eq!(
        produces,
        vec![
            "order.alias",
            "order.assigned",
            "order.cast",
            "order.ctor",
            "order.factory",
            "order.inject",
            "order.kafkajs",
            "order.local_new",
            "order.non_null",
            "order.ns_field",
            "order.optional",
            "order.param",
            "order.private_field",
            "order.subclass",
        ]
    );
    assert_eq!(consumes, vec!["order.sub_arr", "order.sub_obj"]);

    let (neg_produces, neg_consumes) = topics("typescript/non-kafka-send.ts");
    assert!(neg_produces.is_empty(), "{neg_produces:?}");
    assert!(neg_consumes.is_empty(), "{neg_consumes:?}");

    let (cjs_produces, cjs_consumes) = topics("typescript/commonjs-kafka.js");
    assert_eq!(cjs_produces, vec!["order.cjs"]);
    assert!(cjs_consumes.is_empty(), "{cjs_consumes:?}");

    let (cov_produces, cov_consumes) = topics("typescript/coverage-forms.ts");
    assert_eq!(
        cov_produces,
        vec!["order.ns_factory", "order.pkg_ns", "order.tpl"]
    );
    assert_eq!(cov_consumes, vec!["order.sub_spread"]);

    let (cjs_cov_produces, cjs_cov_consumes) = topics("typescript/coverage-cjs.js");
    assert_eq!(
        cjs_cov_produces,
        vec!["order.cjs_export", "order.cjs_ns", "order.cjs_pkg"]
    );
    assert!(cjs_cov_consumes.is_empty(), "{cjs_cov_consumes:?}");
}

#[test]
fn typescript_kafka_prefilter_skips_plain_words_and_allows_comments() {
    use crate::codebase::lang_frontends::kafka_ts::may_contain_kafka_call;
    assert!(!may_contain_kafka_call("const send = () => {}; send('x');"));
    assert!(!may_contain_kafka_call(
        "emailsQueue.add('sendWelcome', {});"
    ));
    assert!(may_contain_kafka_call(
        "this.client.send('order.nest', {});"
    ));
    assert!(may_contain_kafka_call(
        "this.client./*c*/send('order.nest', {});"
    ));
    assert!(may_contain_kafka_call(
        "consumer.\n  subscribe({ topic: 'a' });"
    ));
    assert!(!may_contain_kafka_call(""));

    let session = crate::codebase::analysis_session::AnalysisSession::disabled();
    let empty: std::sync::Arc<str> = std::sync::Arc::from("export const ok = 1;");
    assert_eq!(
        session.kafka_ts_topics(Path::new("empty.ts"), &empty),
        (Vec::new(), Vec::new())
    );
    let src: std::sync::Arc<str> = std::sync::Arc::from(source(
        "kafka-languages/regressions",
        "typescript/coverage-forms.ts",
    ));
    let first = session.kafka_ts_topics(Path::new("coverage-forms.ts"), &src);
    let second = session.kafka_ts_topics(Path::new("coverage-forms.ts"), &src);
    assert_eq!(first, second);
    assert_eq!(
        first.0,
        vec!["order.ns_factory", "order.pkg_ns", "order.tpl"]
    );
}
