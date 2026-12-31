use super::kafka_ts_bindings::KafkaEnv;
use super::kafka_ts_collect::collect_env;
use super::kafka_ts_frames::{unwrap_expr, walk_with_frames, Frame, FrameHandler};
use super::kafka_ts_topics::{collect_subscribe_topics, object_topic, static_topic_literal};
use crate::codebase::analysis_session::AnalysisSession;
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{CallExpression, Expression, Program};
use oxc_semantic::SemanticBuilder;
use std::path::Path;
use std::sync::Arc;

pub(super) fn extract_from_source(source: &str, path: &Path) -> (Vec<String>, Vec<String>) {
    if !may_contain_kafka_call(source) {
        return (Vec::new(), Vec::new());
    }
    extract_in_session(path, &Arc::from(source), None)
}

pub(super) fn extract_in_session(
    path: &Path,
    source: &Arc<str>,
    session: Option<&AnalysisSession>,
) -> (Vec<String>, Vec<String>) {
    if !may_contain_kafka_call(source) {
        return (Vec::new(), Vec::new());
    }
    match session {
        Some(session) => session.kafka_ts_topics(path, source),
        None => crate::ast::with_recovered_program_status_observed(
            path,
            Arc::clone(source),
            || {},
            |p, _, _, _| extract(p),
        )
        .unwrap_or_default(),
    }
}

pub(crate) fn may_contain_kafka_call(source: &str) -> bool {
    has_member_access(source, "send") || has_member_access(source, "subscribe")
}

fn has_member_access(source: &str, name: &str) -> bool {
    let bytes = source.as_bytes();
    source.match_indices(name).any(|(idx, _)| {
        let end = idx + name.len();
        if idx > 0 && is_ident_byte(bytes[idx - 1]) {
            return false;
        }
        if end < bytes.len() && is_ident_byte(bytes[end]) {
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

pub(crate) fn extract(program: &Program<'_>) -> (Vec<String>, Vec<String>) {
    let semantic = SemanticBuilder::new().build(program).semantic;
    let env = collect_env(program, semantic.scoping());
    let mut collector = CallCollector {
        env: &env,
        produces: Vec::new(),
        consumes: Vec::new(),
    };
    walk_with_frames(program, &mut collector);
    collector.produces.sort();
    collector.produces.dedup();
    collector.consumes.sort();
    collector.consumes.dedup();
    (collector.produces, collector.consumes)
}

struct CallCollector<'e, 'a> {
    env: &'e KafkaEnv<'a>,
    produces: Vec<String>,
    consumes: Vec<String>,
}

impl<'a> FrameHandler<'a> for CallCollector<'_, 'a> {
    fn on_call(&mut self, frame: Option<Frame>, call: &CallExpression<'a>) {
        let Expression::StaticMemberExpression(member) = unwrap_expr(&call.callee) else {
            return;
        };
        let Some(first) = call
            .arguments
            .first()
            .and_then(|a| a.as_expression())
            .map(unwrap_ts_wrappers)
        else {
            return;
        };
        match (member.property.name.as_str(), first) {
            ("send", Expression::ObjectExpression(obj)) => self.produces.extend(object_topic(obj)),
            ("send", _) => {
                if let Some(topic) = static_topic_literal(first) {
                    if self.env.is_kafka_receiver(&member.object, frame) {
                        self.produces.push(topic);
                    }
                }
            }
            ("subscribe", arg) => collect_subscribe_topics(arg, &mut self.consumes),
            _ => {}
        }
    }
}
