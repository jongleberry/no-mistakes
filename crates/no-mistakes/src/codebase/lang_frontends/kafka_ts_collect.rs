use super::kafka_ts_bindings::{merge_status, update_map, KafkaEnv, ReceiverStatus};
use super::kafka_ts_frames::{
    key_name, referenced_symbol, this_field_target, walk_with_frames, Frame, FrameHandler,
};
use super::kafka_ts_imports::collect_imports;
use super::kafka_ts_types::{ClassPass, TypePass};
use oxc_ast::ast::{
    AssignmentExpression, AssignmentTarget, Expression, FormalParameter, Program,
    PropertyDefinition, TSType, VariableDeclarator,
};
use oxc_ast_visit::Visit;
use oxc_semantic::{Scoping, SymbolId};

pub(super) fn collect_env<'a>(program: &'a Program<'a>, scoping: &'a Scoping) -> KafkaEnv<'a> {
    let mut env = KafkaEnv::new(scoping, collect_imports(program));
    if env.imports.is_empty() {
        return env;
    }
    let mut classes = ClassPass { env: &mut env };
    walk_with_frames(program, &mut classes);
    for _ in 0..8 {
        let mut pass = TypePass {
            env: &mut env,
            changed: false,
        };
        walk_with_frames(program, &mut pass);
        pass.visit_program(program);
        if !pass.changed {
            break;
        }
    }
    for _ in 0..8 {
        let mut pass = BindingPass {
            env: &mut env,
            changed: false,
        };
        walk_with_frames(program, &mut pass);
        if !pass.changed {
            break;
        }
    }
    env
}

struct BindingPass<'e, 'a> {
    env: &'e mut KafkaEnv<'a>,
    changed: bool,
}

impl BindingPass<'_, '_> {
    fn mark_field(
        &mut self,
        frame: Frame,
        is_static: bool,
        name: String,
        ty: Option<&TSType<'_>>,
        expr: Option<&Expression<'_>>,
        record_not_kafka: bool,
    ) {
        let key = (frame.class_idx, is_static, name);
        let status = merge_status(
            ty.map(|t| self.env.classify_type(t)),
            expr.map_or(ReceiverStatus::NotKafka, |e| {
                self.env.classify_expr(e, Some(frame))
            }),
        );
        if status == ReceiverStatus::NotKafka && !record_not_kafka {
            return;
        }
        let merged = merge_status(self.env.field_status.get(&key).copied(), status);
        if self.env.field_status.get(&key).copied() != Some(merged) {
            self.env.field_status.insert(key, merged);
            self.changed = true;
        }
    }

    fn mark_val(
        &mut self,
        sym: SymbolId,
        frame: Option<Frame>,
        ty: Option<&TSType<'_>>,
        expr: Option<&Expression<'_>>,
    ) {
        let status = merge_status(
            ty.map(|t| self.env.classify_type(t)),
            expr.map_or(ReceiverStatus::NotKafka, |e| {
                self.env.classify_expr(e, frame)
            }),
        );
        if status == ReceiverStatus::NotKafka {
            return;
        }
        self.changed |= update_map(&mut self.env.value_status, sym, status);
    }
}

impl<'a> FrameHandler<'a> for BindingPass<'_, 'a> {
    fn on_property(&mut self, frame: Frame, prop: &PropertyDefinition<'a>) {
        if let Some(name) = key_name(&prop.key) {
            let ty = prop.type_annotation.as_deref().map(|a| &a.type_annotation);
            self.mark_field(frame, prop.r#static, name, ty, prop.value.as_ref(), true);
        }
    }
    fn on_parameter(&mut self, frame: Option<Frame>, param: &FormalParameter<'a>) {
        if let Some(id) = param.pattern.get_binding_identifier() {
            let ty = param.type_annotation.as_deref().map(|a| &a.type_annotation);
            let init = param.initializer.as_deref();
            if let Some(sym) = id.symbol_id.get() {
                self.mark_val(sym, frame, ty, init);
            }
            if param.accessibility.is_some() || param.readonly || param.r#override {
                if let Some(frame) = frame.filter(|f| f.in_constructor) {
                    self.mark_field(frame, false, id.name.to_string(), ty, init, true);
                }
            }
        }
    }
    fn on_declarator(&mut self, frame: Option<Frame>, decl: &VariableDeclarator<'a>) {
        if let Some(sym) = decl
            .id
            .get_binding_identifier()
            .and_then(|id| id.symbol_id.get())
        {
            let ty = decl.type_annotation.as_deref().map(|a| &a.type_annotation);
            self.mark_val(sym, frame, ty, decl.init.as_ref());
        }
    }
    fn on_assignment(&mut self, frame: Option<Frame>, assign: &AssignmentExpression<'a>) {
        if let (Some(f), Some(name)) = (frame, this_field_target(&assign.left)) {
            self.mark_field(f, f.is_static, name, None, Some(&assign.right), false);
        } else if let AssignmentTarget::AssignmentTargetIdentifier(id) = &assign.left {
            if let Some(sym) = referenced_symbol(self.env.scoping, id) {
                self.mark_val(sym, frame, None, Some(&assign.right));
            }
        }
    }
}
