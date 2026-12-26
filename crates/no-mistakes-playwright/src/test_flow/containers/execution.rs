use super::{reads, References};
use no_mistakes_ts_facts::fx::FxHashSet;
use oxc_ast::{
    ast::{ClassElement, Expression, MethodDefinitionKind, PropertyKey},
    AstKind,
};
use oxc_ast_visit::Visit;
use oxc_span::GetSpan;

/// A function normally introduces a deferred body, including parameter defaults.
/// Targets are visited after their enclosing call, so we can mark an inline
/// function or constructor before the ordinary AST walk reaches its body.
#[derive(Default)]
pub(super) struct Execution {
    deferred_depth: usize,
    invoked: FxHashSet<u32>,
}

impl Execution {
    pub(super) fn invoke(&mut self, start: u32) {
        self.invoked.insert(start);
    }

    pub(super) fn deferred(&self) -> bool {
        self.deferred_depth != 0
    }

    fn defers(&self, kind: AstKind<'_>) -> bool {
        reads::is_function(kind) && !self.invoked.contains(&kind.span().start)
    }

    pub(super) fn leave(&mut self, kind: AstKind<'_>) {
        self.deferred_depth -= usize::from(self.defers(kind));
    }
}

impl<'ast> References<'_, '_, 'ast> {
    pub(super) fn enter_execution(&mut self, kind: AstKind<'ast>) {
        self.execution.deferred_depth += usize::from(self.execution.defers(kind));
        if self.execution.deferred() {
            return;
        }
        if let AstKind::AwaitExpression(awaited) = kind {
            if super::implicit::resolves_thenable(self.syntax, &awaited.argument, false) {
                self.facts.references.invokes_inline = true;
                self.facts.operations.invokes_inline = true;
            }
        }
        self.operator_effects(kind);
        match kind {
            AstKind::StaticMemberExpression(member) => self.literal_member(
                member.object.get_inner_expression(),
                Some(member.property.name.as_str()),
                false,
            ),
            AstKind::ComputedMemberExpression(member) => self.literal_member(
                member.object.get_inner_expression(),
                super::members::computed_key(member),
                false,
            ),
            AstKind::SpreadElement(spread) => {
                if matches!(
                    self.syntax.semantic.nodes().parent_kind(spread.node_id()),
                    AstKind::ObjectExpression(_)
                ) {
                    self.read_spread(&spread.argument);
                } else {
                    self.iterate(&spread.argument);
                }
            }
            AstKind::TaggedTemplateExpression(tagged) => {
                self.invoke_target(&tagged.tag);
                for substitution in &tagged.quasi.expressions {
                    self.record_target(substitution);
                }
            }
            AstKind::NewExpression(new) => {
                self.invoke_target(&new.callee);
                self.record_arguments(&new.arguments);
                if let Expression::ClassExpression(class) = new.callee.get_inner_expression() {
                    for element in &class.body.body {
                        match element {
                            ClassElement::MethodDefinition(method)
                                if method.kind == MethodDefinitionKind::Constructor =>
                            {
                                self.method_target(&method.value);
                            }
                            ClassElement::PropertyDefinition(field) => {
                                self.execution.invoke(field.span.start);
                            }
                            ClassElement::AccessorProperty(field) => {
                                self.execution.invoke(field.span.start);
                            }
                            _ => {}
                        }
                    }
                }
            }
            _ => {}
        }
    }

    pub(super) fn visit_body(&self, start: u32, node: oxc_semantic::NodeId) -> bool {
        self.execution.invoked.contains(&start) || !super::only_stored(node, self.syntax.semantic)
    }

    pub(super) fn coerce_key(&mut self, key: &PropertyKey<'ast>) {
        if !self.execution.deferred() {
            if let Some(expr) = key.as_expression() {
                self.string_hint(expr);
            }
        }
    }

    fn operator_effects(&mut self, kind: AstKind<'ast>) {
        use oxc_syntax::operator::BinaryOperator;
        match kind {
            AstKind::UnaryExpression(expr)
                if expr.operator.is_arithmetic() || expr.operator.is_bitwise() =>
            {
                self.coerce(&expr.argument);
            }
            AstKind::BinaryExpression(expr) => match expr.operator {
                BinaryOperator::StrictEquality | BinaryOperator::StrictInequality => {}
                BinaryOperator::Instanceof => self.literal_member(
                    expr.right.get_inner_expression(),
                    Some("Symbol.hasInstance"),
                    true,
                ),
                BinaryOperator::In => self.string_hint(&expr.left),
                _ => {
                    self.coerce(&expr.left);
                    self.coerce(&expr.right);
                }
            },
            AstKind::AssignmentExpression(expr)
                if expr.operator.is_arithmetic() || expr.operator.is_bitwise() =>
            {
                if let Some(target) = expr.left.as_simple_assignment_target() {
                    self.convert_target(target);
                }
                self.coerce(&expr.right);
            }
            AstKind::UpdateExpression(expr) => self.convert_target(&expr.argument),
            AstKind::ComputedMemberExpression(member) => self.string_hint(&member.expression),
            AstKind::TemplateLiteral(template)
                if !matches!(
                    self.syntax.semantic.nodes().parent_kind(template.node_id()),
                    AstKind::TaggedTemplateExpression(_)
                ) =>
            {
                for part in &template.expressions {
                    self.string_hint(part);
                }
            }
            _ => {}
        }
    }

    // Copying enumerable properties reads getters but does not call stored methods.
    fn read_spread(&mut self, value: &Expression<'ast>) {
        match value.get_inner_expression() {
            Expression::ConditionalExpression(choice) => {
                self.read_spread(&choice.consequent);
                self.read_spread(&choice.alternate);
            }
            Expression::LogicalExpression(choice) => {
                self.read_spread(&choice.left);
                self.read_spread(&choice.right);
            }
            Expression::SequenceExpression(seq) => {
                if let Some(last) = seq.expressions.last() {
                    self.read_spread(last);
                }
            }
            other => self.literal_member(other, None, false),
        }
    }

    pub(super) fn field(
        &mut self,
        start: u32,
        is_static: bool,
        key: &PropertyKey<'ast>,
        value: Option<&Expression<'ast>>,
    ) {
        // Even instance keys run when the class is defined. Only their
        // initializers wait for construction.
        self.visit_property_key(key);
        if let Some(value) = value {
            let deferred = usize::from(!is_static && !self.execution.invoked.contains(&start));
            self.execution.deferred_depth += deferred;
            self.visit_expression(value);
            self.execution.deferred_depth -= deferred;
        }
    }
}
