use no_mistakes_ts_facts::fx::FxHashSet;
use no_mistakes_ts_facts::syntax_helpers::{static_property_key_name, unwrap_ts_wrappers};
use oxc_ast::ast::{AssignmentTarget, ChainElement, Expression, IdentifierReference, PropertyKey};
use oxc_semantic::{Scoping, SymbolId};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) struct Frame {
    pub class_idx: usize,
    pub is_static: bool,
    pub in_constructor: bool,
}

#[derive(Default)]
pub(super) struct FrameTracker {
    next_class: usize,
    class_stack: Vec<usize>,
    frames: Vec<Option<Frame>>,
    method_functions: FxHashSet<u32>,
}

impl FrameTracker {
    pub(super) fn current(&self) -> Option<Frame> {
        self.frames.last().copied().flatten()
    }

    pub(super) fn enter_class(&mut self) -> usize {
        let idx = self.next_class;
        self.next_class += 1;
        self.class_stack.push(idx);
        idx
    }

    pub(super) fn leave_class(&mut self) {
        self.class_stack.pop();
    }

    pub(super) fn enter_member(&mut self, is_static: bool, in_constructor: bool) {
        let frame = self.class_stack.last().copied().map(|class_idx| Frame {
            class_idx,
            is_static,
            in_constructor,
        });
        self.frames.push(frame);
    }

    pub(super) fn mark_method_fn(&mut self, start: u32) {
        self.method_functions.insert(start);
    }

    pub(super) fn enter_function(&mut self, start: u32) {
        let frame = self
            .method_functions
            .remove(&start)
            .then(|| self.current())
            .flatten();
        self.frames.push(frame);
    }

    pub(super) fn enter_arrow(&mut self) {
        let frame = self.current().map(|f| Frame {
            in_constructor: false,
            ..f
        });
        self.frames.push(frame);
    }

    pub(super) fn leave_frame(&mut self) {
        self.frames.pop();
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
