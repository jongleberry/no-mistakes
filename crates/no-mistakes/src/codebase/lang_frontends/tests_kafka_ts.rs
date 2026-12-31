use super::tests_kafka::source;
use crate::codebase::lang_frontends::kafka::KafkaFile;
use crate::codebase::lang_frontends::kafka_ts::{
    extract_from_program, may_contain_kafka_call, KafkaTsFacts,
};
use std::path::Path;
use std::sync::Arc;

pub(super) fn scan(rel: &str) -> KafkaTsFacts {
    let text = source("kafka-languages/regressions", rel);
    let src: Arc<str> = Arc::from(text.as_str());
    crate::ast::with_recovered_program_status_observed(
        Path::new(rel),
        src,
        || {},
        |p, _, _, _| extract_from_program(p, &text, None),
    )
    .unwrap_or_default()
}

#[test]
fn typescript_kafka_tracks_bound_kafka_receivers_and_skips_http_or_shadowed_sends() {
    let facts = scan("typescript/nest-receivers.ts");
    assert_eq!(
        facts.produces,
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
    assert_eq!(facts.consumes, vec!["order.sub_arr", "order.sub_obj"]);
    assert!(facts.unanalyzable.is_empty(), "{:?}", facts.unanalyzable);

    let neg = scan("typescript/non-kafka-send.ts");
    assert!(neg.produces.is_empty(), "{:?}", neg.produces);
    assert!(neg.consumes.is_empty(), "{:?}", neg.consumes);
    assert!(neg.unanalyzable.is_empty(), "{:?}", neg.unanalyzable);

    let cjs = scan("typescript/commonjs-kafka.js");
    assert_eq!(cjs.produces, vec!["order.cjs"]);
    assert!(cjs.consumes.is_empty(), "{:?}", cjs.consumes);
    let cjs_unknown: Vec<_> = cjs
        .unanalyzable
        .iter()
        .map(|(_, t, _)| t.as_str())
        .collect();
    assert_eq!(cjs_unknown, vec!["ok", "pong"]);

    let cov = scan("typescript/coverage-forms.ts");
    assert_eq!(
        cov.produces,
        vec!["order.ns_factory", "order.pkg_ns", "order.tpl"]
    );
    assert_eq!(cov.consumes, vec!["order.sub_spread"]);
    let cov_unknown: Vec<_> = cov
        .unanalyzable
        .iter()
        .map(|(_, t, _)| t.as_str())
        .collect();
    assert_eq!(cov_unknown, vec!["fake.bad_factory", "fake.not_obj"]);

    let cjs_cov = scan("typescript/coverage-cjs.js");
    assert_eq!(
        cjs_cov.produces,
        vec!["order.cjs_export", "order.cjs_ns", "order.cjs_pkg"]
    );
    assert!(cjs_cov.consumes.is_empty(), "{:?}", cjs_cov.consumes);
    assert!(
        cjs_cov.unanalyzable.is_empty(),
        "{:?}",
        cjs_cov.unanalyzable
    );
}

#[test]
fn typescript_kafka_tracks_inheritance_on_module_init_and_widening_assertions() {
    let facts = scan("typescript/nest-inheritance-and-init.ts");
    assert_eq!(
        facts.produces,
        vec![
            "order.angle_proxy",
            "order.as_proxy",
            "order.inherited",
            "order.on_init",
            "order.reassigned",
            "order.satisfies",
        ]
    );
    assert!(facts.consumes.is_empty(), "{:?}", facts.consumes);
    assert!(facts.unanalyzable.is_empty(), "{:?}", facts.unanalyzable);
}

#[test]
fn typescript_kafka_reports_unanalyzable_origins_and_keeps_proven_non_kafka_silent() {
    let facts = scan("typescript/nest-unanalyzable.ts");
    assert!(facts.produces.is_empty(), "{:?}", facts.produces);
    assert!(facts.consumes.is_empty(), "{:?}", facts.consumes);
    let topics: Vec<_> = facts
        .unanalyzable
        .iter()
        .map(|(_, t, _)| t.as_str())
        .collect();
    assert_eq!(
        topics,
        vec![
            "order.ext_base",
            "order.reexport",
            "order.instance",
            "order.factory",
            "order.ns_instance",
            "order.ns_factory",
            "order.proxy",
        ]
    );
    assert!(matches!(
        KafkaFile::from_path(Path::new("a.ts")),
        KafkaFile::TypeScript
    ));
}

#[test]
fn typescript_kafka_prefilter_skips_plain_words_and_allows_comments() {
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
}
