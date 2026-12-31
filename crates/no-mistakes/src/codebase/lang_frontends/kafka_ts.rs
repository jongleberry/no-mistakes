use super::kafka_ts_bindings::KafkaEnv;
use super::kafka_ts_collect::collect_env;
use super::kafka_ts_frames::{unwrap_expr, FrameTracker};
use super::kafka_ts_topics::{collect_subscribe_topics, object_topic, static_topic_literal};
use crate::codebase::analysis_session::AnalysisSession;
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{
    AccessorProperty, ArrowFunctionExpression, CallExpression, Class, Expression, Function,
    MethodDefinition, Program, PropertyDefinition, StaticBlock,
};
use oxc_ast_visit::{walk, Visit};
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
        Some(session) => session
            .with_recovered_program(path, source, |p, _, _| extract(p))
            .unwrap_or_default(),
        None => crate::ast::with_recovered_program_status_observed(
            path,
            Arc::clone(source),
            || {},
            |p, _, _, _| extract(p),
        )
        .unwrap_or_default(),
    }
}

fn may_contain_kafka_call(source: &str) -> bool {
    source.contains("send") || source.contains("subscribe")
}

fn extract(program: &Program<'_>) -> (Vec<String>, Vec<String>) {
    let semantic = SemanticBuilder::new().build(program).semantic;
    let env = collect_env(program, semantic.scoping());
    let mut collector = CallCollector {
        env: &env,
        tracker: FrameTracker::default(),
        produces: Vec::new(),
        consumes: Vec::new(),
    };
    collector.visit_program(program);
    collector.produces.sort();
    collector.produces.dedup();
    collector.consumes.sort();
    collector.consumes.dedup();
    (collector.produces, collector.consumes)
}

struct CallCollector<'e, 'a> {
    env: &'e KafkaEnv<'a>,
    tracker: FrameTracker,
    produces: Vec<String>,
    consumes: Vec<String>,
}

impl<'a> Visit<'a> for CallCollector<'_, 'a> {
    fn visit_class(&mut self, class: &Class<'a>) {
        self.tracker.enter_class();
        walk::walk_class(self, class);
        self.tracker.leave_class();
    }
    fn visit_method_definition(&mut self, method: &MethodDefinition<'a>) {
        self.tracker.mark_method_fn(method.value.span.start);
        self.tracker
            .enter_member(method.r#static, method.kind.is_constructor());
        walk::walk_method_definition(self, method);
        self.tracker.leave_frame();
    }
    fn visit_property_definition(&mut self, prop: &PropertyDefinition<'a>) {
        self.tracker.enter_member(prop.r#static, false);
        walk::walk_property_definition(self, prop);
        self.tracker.leave_frame();
    }
    fn visit_accessor_property(&mut self, prop: &AccessorProperty<'a>) {
        self.tracker.enter_member(prop.r#static, false);
        walk::walk_accessor_property(self, prop);
        self.tracker.leave_frame();
    }
    fn visit_static_block(&mut self, block: &StaticBlock<'a>) {
        self.tracker.enter_member(true, true);
        walk::walk_static_block(self, block);
        self.tracker.leave_frame();
    }
    fn visit_function(&mut self, func: &Function<'a>, flags: oxc_syntax::scope::ScopeFlags) {
        self.tracker.enter_function(func.span.start);
        walk::walk_function(self, func, flags);
        self.tracker.leave_frame();
    }
    fn visit_arrow_function_expression(&mut self, arrow: &ArrowFunctionExpression<'a>) {
        self.tracker.enter_arrow();
        walk::walk_arrow_function_expression(self, arrow);
        self.tracker.leave_frame();
    }
    fn visit_call_expression(&mut self, call: &CallExpression<'a>) {
        self.collect_call(call);
        walk::walk_call_expression(self, call);
    }
}

impl CallCollector<'_, '_> {
    fn collect_call(&mut self, call: &CallExpression<'_>) {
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
                    if self
                        .env
                        .is_kafka_receiver(&member.object, self.tracker.current())
                    {
                        self.produces.push(topic);
                    }
                }
            }
            ("subscribe", arg) => collect_subscribe_topics(arg, &mut self.consumes),
            _ => {}
        }
    }
}
