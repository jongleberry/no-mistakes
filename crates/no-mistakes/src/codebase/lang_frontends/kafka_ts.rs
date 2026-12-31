use super::kafka_ts_bindings::{KafkaEnv, ReceiverStatus};
use super::kafka_ts_collect::collect_env;
use super::kafka_ts_frames::{unwrap_expr, walk_with_frames, Frame, FrameHandler};
use super::kafka_ts_imports::program_may_have_kafka_or_unknown_import;
use super::kafka_ts_topics::{collect_subscribe_topics, object_topic, static_topic_literal};
use crate::codebase::ts_source::facts::{TsFactContext, TsFactPlan};
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{CallExpression, Expression, Program};
use oxc_ast_visit::{walk, Visit};
use oxc_semantic::{Scoping, SemanticBuilder, SemanticBuilderReturn};
use std::path::Path;
use std::sync::Arc;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct KafkaTsFacts {
    pub produces: Vec<String>,
    pub consumes: Vec<String>,
    /// `(1-based line, topic)` for positional `.send("...")` calls whose
    /// receiver origin could not be determined in this file.
    pub unanalyzable: Vec<(usize, String)>,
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

fn has_member_access(source: &str, name: &str) -> bool {
    let bytes = source.as_bytes();
    source.match_indices(name).any(|(idx, _)| {
        let end = idx + name.len();
        if (idx > 0 && is_ident_byte(bytes[idx - 1]))
            || (end < bytes.len() && is_ident_byte(bytes[end]))
        {
            return false;
        }
        let mut back = idx;
        while back > 0 && bytes[back - 1].is_ascii_whitespace() {
            back -= 1;
        }
        back > 0
            && (bytes[back - 1] == b'.'
                || (back >= 2 && bytes[back - 2] == b'*' && bytes[back - 1] == b'/'))
    })
}

fn is_ident_byte(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'$')
}

pub(crate) fn extract_from_program(
    program: &Program<'_>,
    source: &str,
    existing_scoping: Option<&Scoping>,
) -> KafkaTsFacts {
    let mut facts = KafkaTsFacts::default();
    let mut quick = QuickScan {
        facts: &mut facts,
        has_positional_send: false,
    };
    quick.visit_program(program);
    let has_positional_send = quick.has_positional_send;
    if has_positional_send && program_may_have_kafka_or_unknown_import(program) {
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
    facts.consumes.sort();
    facts.consumes.dedup();
    facts.unanalyzable.sort();
    facts.unanalyzable.dedup();
    facts
}

fn send_and_subscribe_parts<'a>(
    call: &'a CallExpression<'a>,
) -> Option<(&'a str, &'a Expression<'a>, &'a Expression<'a>)> {
    let Expression::StaticMemberExpression(member) = unwrap_expr(&call.callee) else {
        return None;
    };
    let first = call
        .arguments
        .first()
        .and_then(|a| a.as_expression())
        .map(unwrap_ts_wrappers)?;
    Some((member.property.name.as_str(), &member.object, first))
}

struct QuickScan<'f> {
    facts: &'f mut KafkaTsFacts,
    has_positional_send: bool,
}

impl<'a> Visit<'a> for QuickScan<'_> {
    fn visit_call_expression(&mut self, call: &CallExpression<'a>) {
        if let Some((method, _, first)) = send_and_subscribe_parts(call) {
            match (method, first) {
                ("send", Expression::ObjectExpression(obj)) => {
                    self.facts.produces.extend(object_topic(obj));
                }
                ("send", _) if static_topic_literal(first).is_some() => {
                    self.has_positional_send = true;
                }
                ("subscribe", arg) => collect_subscribe_topics(arg, &mut self.facts.consumes),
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
            ReceiverStatus::Unanalyzable => {
                let offset = (call.span.start as usize).min(self.source.len());
                let line = self.source.as_bytes()[..offset]
                    .iter()
                    .filter(|&&b| b == b'\n')
                    .count()
                    + 1;
                self.facts.unanalyzable.push((line, topic));
            }
            ReceiverStatus::NotKafka => {}
        }
    }
}
