use super::{syntax::Syntax, LOCATORS};
use oxc_ast::{
    ast::{
        ArrowFunctionExpression, CallExpression, Expression, Function, ObjectPropertyKind,
        SimpleAssignmentTarget,
    },
    AstKind,
};
use oxc_ast_visit::Visit;
use oxc_semantic::{ScopeFlags, SymbolId};
use std::sync::Arc;
mod calls;
mod conversions;
mod execution;
pub(super) mod implicit;
mod members;
mod stored;
pub(super) use self::{calls::is_collection_method, stored::only_stored};
mod reads;
pub(in crate::test_flow) use reads::is_state_read;

#[derive(Clone, Copy, Default)]
pub enum Trial {
    #[default]
    Absent,
    Literal(bool),
    Binding(SymbolId),
    Unknown,
}

#[derive(Default)]
pub struct ContainerFacts {
    pub getters: Option<Box<ContainerReferences>>,
    pub references: ContainerReferences,
    pub operations: ContainerReferences,
    pub locator_receivers: Vec<SymbolId>,
    pub trial: Trial,
    pub literal_options: bool,
    /// The properties of an object literal whose values are all plain.
    pub record: Option<Vec<(Arc<str>, super::Value)>>,
    /// The elements of an array literal whose values are all plain.
    pub elements: Option<Vec<super::Value>>,
}

#[derive(Default)]
pub struct ContainerReferences {
    pub bindings: Vec<SymbolId>,
    pub invokes_inline: bool,
    pub invoked_bindings: Vec<SymbolId>,
    pub active_bindings: Vec<SymbolId>,
    pub uses_this: bool,
    pub uses_hook_object: bool,
    pub active_hook_object: bool,
    /// Calls something other than a locator or a state read.
    pub calls_other: bool,
    /// The bindings those reads are made on, which must be pages or locators.
    pub read_roots: Vec<SymbolId>,
}

impl ContainerReferences {
    pub fn extend(&mut self, other: Self) {
        self.bindings.extend(other.bindings);
        self.invokes_inline |= other.invokes_inline;
        self.invoked_bindings.extend(other.invoked_bindings);
        self.active_bindings.extend(other.active_bindings);
        self.uses_this |= other.uses_this;
        self.uses_hook_object |= other.uses_hook_object;
        self.active_hook_object |= other.active_hook_object;
        self.calls_other |= other.calls_other;
        self.read_roots.extend(other.read_roots);
    }
}

// An object or array can carry fixtures without providing a stable sequence
// of Playwright effects. Record references without evaluating its contents.
pub(super) fn collect<'ast>(
    syntax: &Syntax<'_, 'ast>,
    expression: &Expression<'ast>,
    trial: Trial,
) -> ContainerFacts {
    let mut visitor = References {
        syntax,
        operation_depth: 0,
        await_depth: 0,
        execution: execution::Execution::default(),
        facts: ContainerFacts {
            trial,
            getters: members::getters(syntax, expression),
            literal_options: matches!(expression, Expression::ObjectExpression(object)
                if object.properties.iter().all(|property| matches!(property,
                    ObjectPropertyKind::ObjectProperty(property)
                        if !property.key.is_computed()
                            && is_literal_option(&property.value)))),
            ..ContainerFacts::default()
        },
    };
    visitor.visit_expression(expression);
    visitor.facts
}

fn is_literal_option(value: &Expression<'_>) -> bool {
    let value = value.get_inner_expression();
    value.is_literal() || value.is_no_substitution_template()
}

struct References<'a, 'b, 'ast> {
    syntax: &'a Syntax<'b, 'ast>,
    facts: ContainerFacts,
    operation_depth: usize,
    await_depth: usize,
    execution: execution::Execution,
}

impl<'ast> Visit<'ast> for References<'_, '_, 'ast> {
    fn visit_function(&mut self, function: &Function<'ast>, flags: ScopeFlags) {
        if self.visit_body(function.span.start, function.node_id()) {
            oxc_ast_visit::walk::walk_function(self, function, flags);
        }
    }

    fn visit_arrow_function_expression(&mut self, arrow: &ArrowFunctionExpression<'ast>) {
        if self.visit_body(arrow.span.start, arrow.node_id()) {
            oxc_ast_visit::walk::walk_arrow_function_expression(self, arrow);
        }
    }

    fn visit_call_expression(&mut self, call: &CallExpression<'ast>) {
        self.collect_call(call);
    }
    fn visit_simple_assignment_target(&mut self, target: &SimpleAssignmentTarget<'ast>) {
        self.check_write(target);
        oxc_ast_visit::walk::walk_simple_assignment_target(self, target);
    }

    fn visit_property_key(&mut self, key: &oxc_ast::ast::PropertyKey<'ast>) {
        self.coerce_key(key);
        oxc_ast_visit::walk::walk_property_key(self, key);
    }

    fn visit_property_definition(&mut self, field: &oxc_ast::ast::PropertyDefinition<'ast>) {
        self.visit_decorators(&field.decorators);
        self.field(
            field.span.start,
            field.r#static,
            &field.key,
            field.value.as_ref(),
        );
    }

    fn visit_accessor_property(&mut self, field: &oxc_ast::ast::AccessorProperty<'ast>) {
        self.visit_decorators(&field.decorators);
        self.field(
            field.span.start,
            field.r#static,
            &field.key,
            field.value.as_ref(),
        );
    }

    fn enter_node(&mut self, kind: AstKind<'ast>) {
        if reads::is_operation(kind) {
            self.operation_depth += 1;
        }
        if matches!(kind, AstKind::AwaitExpression(_)) {
            self.await_depth += 1;
        }
        self.enter_execution(kind);
        let eager = !self.execution.deferred();
        match kind {
            AstKind::IdentifierReference(id) => {
                if let Some(symbol) = self.syntax.symbol(id) {
                    self.record_binding(symbol, true);
                } else if self.syntax.is_hook_object(id) {
                    self.facts.references.uses_hook_object = true;
                    if eager && self.await_depth != 0 {
                        self.facts.references.active_hook_object = true;
                        self.facts.operations.active_hook_object = true;
                    }
                } else if let Some(symbol) = self.syntax.loop_head_symbol(id) {
                    self.record_binding(symbol, self.syntax.is_read(id));
                }
            }
            AstKind::ThisExpression(_) => {
                self.facts.references.uses_this = true;
                self.facts.operations.uses_this |= eager && self.operation_depth != 0;
            }
            _ => {}
        }
    }

    fn leave_node(&mut self, kind: AstKind<'ast>) {
        if reads::is_operation(kind) {
            self.operation_depth -= 1;
        }
        if matches!(kind, AstKind::AwaitExpression(_)) {
            self.await_depth -= 1;
        }
        self.execution.leave(kind);
    }
}
