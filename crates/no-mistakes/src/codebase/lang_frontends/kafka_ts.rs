use super::kafka_ts_bindings::{KafkaEnv, ReceiverStatus};
use super::kafka_ts_collect::collect_env;
use super::kafka_ts_frames::{walk_with_frames, Frame, FrameHandler};
use super::kafka_ts_packages::has_member_access;
use super::kafka_ts_topics::{
    collect_subscribe_topics, is_trivial_non_kafka, line_at, object_topic,
    send_and_subscribe_parts, static_topic_literal, ObjectTopic,
};
use crate::codebase::ts_source::facts::{TsFactContext, TsFactPlan};
use oxc_ast::ast::{CallExpression, Expression, Program};
use oxc_ast_visit::{walk, Visit};
use oxc_semantic::{Scoping, SemanticBuilder, SemanticBuilderReturn};
use std::path::Path;
use std::sync::Arc;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum KafkaAbstainReason {
    Receiver,
    TopicSpread,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct KafkaTsFacts {
    pub produces: Vec<String>,
    pub consumes: Vec<String>,
    pub consumer_lines: std::collections::BTreeMap<String, usize>,
    /// `(1-based line, topic, reason)` for sends with an undecided receiver or a topic
    /// that a later spread or computed key may override.
    pub unanalyzable: Vec<(usize, String, KafkaAbstainReason)>,
    /// `(1-based line, topic)` for `subscribe` topics followed by a spread that may override them.
    pub unanalyzable_consumes: Vec<(usize, String)>,
}

pub(crate) fn for_plan(
    plan: TsFactPlan,
    context: &TsFactContext,
    path: &Path,
    source: &str,
    program: &Program<'_>,
    semantic: Option<&SemanticBuilderReturn<'_>>,
) -> Option<KafkaTsFacts> {
    if !plan.kafka_ts || !context.matches_kafka_ts(path) {
        return None;
    }
    if !may_contain_kafka_call(source) {
        return Some(KafkaTsFacts::default());
    }
    Some(extract_from_program(
        program,
        source,
        semantic.map(|built| built.semantic.scoping()),
    ))
}

pub(crate) fn kafka_ts_scan_fallback(
    path: &Path,
    sources: &crate::codebase::ts_source::SourceStore,
) -> Option<KafkaTsFacts> {
    if !matches!(
        super::kafka::KafkaFile::from_path(path),
        super::kafka::KafkaFile::TypeScript
    ) {
        return None;
    }
    let source = crate::codebase::ts_source::SourceStore::read_any_encoding(Some(sources), path)
        .map_err(|error| {
            sources.record_unread_source(path, super::source_text::SourceLanguage::Queue, &error);
        })
        .ok()?;
    Some(extract_from_source(&source, path))
}

pub(super) fn extract_from_source(source: &str, path: &Path) -> KafkaTsFacts {
    if !may_contain_kafka_call(source) {
        return KafkaTsFacts::default();
    }
    let src: Arc<str> = Arc::from(source);
    crate::ast::with_recovered_program_status_observed(
        path,
        src,
        || {},
        |p, _, _, _| extract_from_program(p, source, None),
    )
    .unwrap_or_default()
}

pub(crate) fn may_contain_kafka_call(source: &str) -> bool {
    has_member_access(source, "send") || has_member_access(source, "subscribe")
}

pub(crate) fn extract_from_program(
    program: &Program<'_>,
    source: &str,
    existing_scoping: Option<&Scoping>,
) -> KafkaTsFacts {
    let mut facts = KafkaTsFacts::default();
    let mut quick = QuickScan {
        source,
        facts: &mut facts,
        has_positional_send: false,
    };
    quick.visit_program(program);
    if quick.has_positional_send {
        let owned;
        let scoping = match existing_scoping {
            Some(scoping) => scoping,
            None => {
                owned = SemanticBuilder::new().build(program).semantic;
                owned.scoping()
            }
        };
        let env = collect_env(program, scoping);
        let mut collector = PositionalCollector {
            env: &env,
            source,
            facts: &mut facts,
        };
        walk_with_frames(program, &mut collector);
    }
    facts.produces.sort();
    facts.produces.dedup();
    facts.consumes = facts.consumer_lines.keys().cloned().collect();
    facts.unanalyzable.sort();
    facts.unanalyzable.dedup();
    facts.unanalyzable_consumes.sort();
    facts.unanalyzable_consumes.dedup();
    facts
}

struct QuickScan<'f, 's> {
    source: &'s str,
    facts: &'f mut KafkaTsFacts,
    has_positional_send: bool,
}

impl<'a> Visit<'a> for QuickScan<'_, '_> {
    fn visit_call_expression(&mut self, call: &CallExpression<'a>) {
        if let Some((method, object, first)) = send_and_subscribe_parts(call) {
            match (method, first) {
                ("send", Expression::ObjectExpression(obj)) => match object_topic(obj) {
                    ObjectTopic::Definite(t) => self.facts.produces.push(t),
                    ObjectTopic::Abstain(t) => self.facts.unanalyzable.push((
                        line_at(self.source, call.span.start),
                        t,
                        KafkaAbstainReason::TopicSpread,
                    )),
                    ObjectTopic::None => {}
                },
                ("send", _)
                    if static_topic_literal(first).is_some() && !is_trivial_non_kafka(object) =>
                {
                    self.has_positional_send = true;
                }
                ("subscribe", arg) => {
                    let sub = collect_subscribe_topics(arg);
                    let line = line_at(self.source, call.span.start);
                    for topic in sub.definite {
                        self.facts.consumer_lines.entry(topic).or_insert(line);
                    }
                    for t in sub.abstain {
                        self.facts.unanalyzable_consumes.push((line, t));
                    }
                }
                _ => {}
            }
        }
        walk::walk_call_expression(self, call);
    }
}

struct PositionalCollector<'e, 'a, 'f> {
    env: &'e KafkaEnv<'a>,
    source: &'f str,
    facts: &'f mut KafkaTsFacts,
}

impl<'a> FrameHandler<'a> for PositionalCollector<'_, 'a, '_> {
    fn on_call(&mut self, frame: Option<Frame>, call: &CallExpression<'a>) {
        let Some(("send", object, first)) = send_and_subscribe_parts(call) else {
            return;
        };
        if matches!(first, Expression::ObjectExpression(_)) {
            return;
        }
        let Some(topic) = static_topic_literal(first) else {
            return;
        };
        match self.env.classify_expr(object, frame) {
            ReceiverStatus::Kafka => self.facts.produces.push(topic),
            ReceiverStatus::Unanalyzable => self.facts.unanalyzable.push((
                line_at(self.source, call.span.start),
                topic,
                KafkaAbstainReason::Receiver,
            )),
            ReceiverStatus::NotKafka | ReceiverStatus::HttpReply => {}
        }
    }
}
