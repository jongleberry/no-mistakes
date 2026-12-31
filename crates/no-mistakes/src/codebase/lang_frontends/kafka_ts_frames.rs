use no_mistakes_ts_facts::fx::FxHashSet;
use no_mistakes_ts_facts::syntax_helpers::{static_property_key_name, unwrap_ts_wrappers};
use oxc_ast::ast::{
    AccessorProperty, ArrowFunctionExpression, AssignmentExpression, AssignmentTarget,
    CallExpression, ChainElement, Class, Expression, FormalParameter, Function,
    IdentifierReference, MethodDefinition, Program, PropertyDefinition, PropertyKey, StaticBlock,
    VariableDeclarator,
};
use oxc_ast_visit::{walk, Visit};
use oxc_semantic::{Scoping, SymbolId};
use oxc_syntax::operator::AssignmentOperator;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) struct Frame {
    pub class_idx: usize,
    pub is_static: bool,
    pub in_constructor: bool,
}

#[derive(Default)]
struct FrameTracker {
    next_class: usize,
    class_stack: Vec<usize>,
    frames: Vec<Option<Frame>>,
    method_functions: FxHashSet<u32>,
}

impl FrameTracker {
    fn current(&self) -> Option<Frame> {
        self.frames.last().copied().flatten()
    }
    fn enter_class(&mut self) -> usize {
        let idx = self.next_class;
        self.class_stack.push(idx);
        self.next_class += 1;
        idx
    }
    fn leave_class(&mut self) {
        self.class_stack.pop();
    }
    fn enter_member(&mut self, is_static: bool, in_constructor: bool) {
        let frame = self.class_stack.last().copied().map(|class_idx| Frame {
            class_idx,
            is_static,
            in_constructor,
        });
        self.frames.push(frame);
    }
    fn mark_method_fn(&mut self, start: u32) {
        self.method_functions.insert(start);
    }
    fn enter_function(&mut self, start: u32) {
        let frame = self
            .method_functions
            .remove(&start)
            .then(|| self.current())
            .flatten();
        self.frames.push(frame);
    }
    fn enter_arrow(&mut self) {
        let frame = self.current().map(|f| Frame {
            in_constructor: false,
            ..f
        });
        self.frames.push(frame);
    }
    fn leave_frame(&mut self) {
        self.frames.pop();
    }
}

pub(super) trait FrameHandler<'a> {
    fn on_class(&mut self, _class_idx: usize, _class: &Class<'a>) {}
    fn on_property(&mut self, _frame: Frame, _prop: &PropertyDefinition<'a>) {}
    fn on_parameter(&mut self, _frame: Option<Frame>, _param: &FormalParameter<'a>) {}
    fn on_declarator(&mut self, _frame: Option<Frame>, _decl: &VariableDeclarator<'a>) {}
    fn on_assignment(&mut self, _frame: Option<Frame>, _assign: &AssignmentExpression<'a>) {}
    fn on_call(&mut self, _frame: Option<Frame>, _call: &CallExpression<'a>) {}
}

pub(super) fn walk_with_frames<'a, H: FrameHandler<'a>>(program: &Program<'a>, handler: &mut H) {
    FrameWalk {
        tracker: FrameTracker::default(),
        handler,
    }
    .visit_program(program);
}

struct FrameWalk<'h, H> {
    tracker: FrameTracker,
    handler: &'h mut H,
}

impl<'a, H: FrameHandler<'a>> Visit<'a> for FrameWalk<'_, H> {
    fn visit_class(&mut self, class: &Class<'a>) {
        let idx = self.tracker.enter_class();
        self.handler.on_class(idx, class);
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
        if let Some(frame) = self.tracker.current() {
            self.handler.on_property(frame, prop);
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
        self.handler.on_parameter(self.tracker.current(), param);
        walk::walk_formal_parameter(self, param);
    }
    fn visit_variable_declarator(&mut self, decl: &VariableDeclarator<'a>) {
        self.handler.on_declarator(self.tracker.current(), decl);
        walk::walk_variable_declarator(self, decl);
    }
    fn visit_assignment_expression(&mut self, assign: &AssignmentExpression<'a>) {
        if assign.operator == AssignmentOperator::Assign {
            self.handler.on_assignment(self.tracker.current(), assign);
        }
        walk::walk_assignment_expression(self, assign);
    }
    fn visit_call_expression(&mut self, call: &CallExpression<'a>) {
        self.handler.on_call(self.tracker.current(), call);
        walk::walk_call_expression(self, call);
    }
}

pub(super) fn referenced_symbol(
    scoping: &Scoping,
    id: &IdentifierReference<'_>,
) -> Option<SymbolId> {
    scoping.get_reference(id.reference_id.get()?).symbol_id()
}

pub(super) fn unwrap_expr<'a, 'b>(mut expr: &'b Expression<'a>) -> &'b Expression<'a> {
    loop {
        let next = unwrap_ts_wrappers(expr);
        if let Expression::ChainExpression(chain) = next {
            match &chain.expression {
                ChainElement::TSNonNullExpression(non_null) => expr = &non_null.expression,
                _ => return next,
            }
        } else {
            return next;
        }
    }
}

pub(super) fn key_name(key: &PropertyKey<'_>) -> Option<String> {
    match key {
        PropertyKey::PrivateIdentifier(id) => Some(format!("#{}", id.name)),
        _ => static_property_key_name(key).map(std::borrow::Cow::into_owned),
    }
}

pub(super) fn this_field_target(target: &AssignmentTarget<'_>) -> Option<String> {
    let (obj, name) = match target {
        AssignmentTarget::StaticMemberExpression(m) => (&m.object, m.property.name.to_string()),
        AssignmentTarget::PrivateFieldExpression(m) => (&m.object, format!("#{}", m.field.name)),
        _ => return None,
    };
    matches!(unwrap_expr(obj), Expression::ThisExpression(_)).then_some(name)
}
