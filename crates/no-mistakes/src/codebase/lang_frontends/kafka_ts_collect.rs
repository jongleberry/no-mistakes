use super::kafka_ts_bindings::KafkaEnv;
use super::kafka_ts_frames::{key_name, this_field_target, Frame, FrameTracker};
use super::kafka_ts_imports::collect_imports;
use oxc_ast::ast::{
    AccessorProperty, ArrowFunctionExpression, AssignmentExpression, Class, Expression,
    FormalParameter, Function, MethodDefinition, Program, PropertyDefinition, StaticBlock, TSType,
    TSTypeAliasDeclaration, VariableDeclarator,
};
use oxc_ast_visit::{walk, Visit};
use oxc_semantic::{Scoping, SymbolId};
use oxc_syntax::operator::AssignmentOperator;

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
            tracker: FrameTracker::default(),
            changed: false,
        };
        pass.visit_program(program);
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
    tracker: FrameTracker,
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

impl<'a> Visit<'a> for BindingPass<'_, 'a> {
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
        if let (Some(frame), Some(name)) = (self.tracker.current(), key_name(&prop.key)) {
            let ty = prop.type_annotation.as_deref().map(|a| &a.type_annotation);
            self.mark_field(frame, prop.r#static, name, ty, prop.value.as_ref());
        }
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
    fn visit_formal_parameter(&mut self, param: &FormalParameter<'a>) {
        let frame = self.tracker.current();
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
        walk::walk_formal_parameter(self, param);
    }
    fn visit_variable_declarator(&mut self, decl: &VariableDeclarator<'a>) {
        if let Some(sym) = decl
            .id
            .get_binding_identifier()
            .and_then(|id| id.symbol_id.get())
        {
            let ty = decl.type_annotation.as_deref().map(|a| &a.type_annotation);
            self.mark_val(sym, self.tracker.current(), ty, decl.init.as_ref());
        }
        walk::walk_variable_declarator(self, decl);
    }
    fn visit_assignment_expression(&mut self, assign: &AssignmentExpression<'a>) {
        if assign.operator == AssignmentOperator::Assign {
            if let Some(frame) = self.tracker.current().filter(|f| f.in_constructor) {
                if let Some(name) = this_field_target(&assign.left) {
                    self.mark_field(frame, frame.is_static, name, None, Some(&assign.right));
                }
            }
        }
        walk::walk_assignment_expression(self, assign);
    }
}
