use super::kafka_ts_bindings::KafkaEnv;
use super::kafka_ts_frames::{key_name, this_field_target, walk_with_frames, Frame, FrameHandler};
use super::kafka_ts_imports::collect_imports;
use oxc_ast::ast::{
    AssignmentExpression, Class, Expression, FormalParameter, Program, PropertyDefinition, TSType,
    TSTypeAliasDeclaration, VariableDeclarator,
};
use oxc_ast_visit::{walk, Visit};
use oxc_semantic::{Scoping, SymbolId};

pub(super) fn collect_env<'a>(program: &'a Program<'a>, scoping: &'a Scoping) -> KafkaEnv<'a> {
    let mut env = KafkaEnv::new(scoping, collect_imports(program));
    if env.imports.is_empty() {
        return env;
    }
    for _ in 0..8 {
        let mut pass = TypePass {
            env: &mut env,
            changed: false,
        };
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

struct TypePass<'e, 'a> {
    env: &'e mut KafkaEnv<'a>,
    changed: bool,
}

impl<'a> Visit<'a> for TypePass<'_, 'a> {
    fn visit_ts_type_alias_declaration(&mut self, decl: &TSTypeAliasDeclaration<'a>) {
        if let Some(sym) = decl.id.symbol_id.get() {
            if !self.env.kafka_types.contains(&sym) && self.env.is_kafka_type(&decl.type_annotation)
            {
                self.changed |= self.env.kafka_types.insert(sym);
            }
        }
        walk::walk_ts_type_alias_declaration(self, decl);
    }
    fn visit_class(&mut self, class: &Class<'a>) {
        if let (Some(id), Some(heritage)) = (&class.id, &class.heritage) {
            if let Some(sym) = id.symbol_id.get() {
                if !self.env.kafka_classes.contains(&sym)
                    && self.env.is_kafka_ctor(&heritage.expression)
                {
                    self.changed |= self.env.kafka_classes.insert(sym);
                }
            }
        }
        walk::walk_class(self, class);
    }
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
    ) {
        let key = (frame.class_idx, is_static, name);
        if self.env.kafka_fields.contains(&key) {
            return;
        }
        let is_kafka = ty.is_some_and(|t| self.env.is_kafka_type(t))
            || expr.is_some_and(|e| self.env.is_kafka_expr(e, Some(frame)));
        if is_kafka {
            self.changed |= self.env.kafka_fields.insert(key);
        }
    }

    fn mark_val(
        &mut self,
        sym: SymbolId,
        frame: Option<Frame>,
        ty: Option<&TSType<'_>>,
        expr: Option<&Expression<'_>>,
    ) {
        if self.env.kafka_values.contains(&sym) {
            return;
        }
        let is_kafka = ty.is_some_and(|t| self.env.is_kafka_type(t))
            || expr.is_some_and(|e| self.env.is_kafka_expr(e, frame));
        if is_kafka {
            self.changed |= self.env.kafka_values.insert(sym);
        }
    }
}

impl<'a> FrameHandler<'a> for BindingPass<'_, 'a> {
    fn on_property(&mut self, frame: Frame, prop: &PropertyDefinition<'a>) {
        if let Some(name) = key_name(&prop.key) {
            let ty = prop.type_annotation.as_deref().map(|a| &a.type_annotation);
            self.mark_field(frame, prop.r#static, name, ty, prop.value.as_ref());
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
                    self.mark_field(frame, false, id.name.to_string(), ty, init);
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
    fn on_assignment(&mut self, frame: Frame, assign: &AssignmentExpression<'a>) {
        if let Some(name) = this_field_target(&assign.left) {
            self.mark_field(frame, frame.is_static, name, None, Some(&assign.right));
        }
    }
}
