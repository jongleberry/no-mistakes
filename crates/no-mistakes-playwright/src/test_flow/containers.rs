use super::{syntax::Syntax, LOCATORS};
use oxc_ast::{
    ast::{CallExpression, Expression, IdentifierReference, ObjectPropertyKind},
    AstKind,
};
use oxc_ast_visit::Visit;
use oxc_semantic::SymbolId;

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
    pub references: ContainerReferences,
    pub operations: ContainerReferences,
    pub locator_receivers: Vec<SymbolId>,
    pub trial: Trial,
    pub literal_options: bool,
    /// The properties of an object literal whose values are all plain.
    pub record: Option<Vec<(std::sync::Arc<str>, super::Value)>>,
}

#[derive(Default)]
pub struct ContainerReferences {
    pub bindings: Vec<SymbolId>,
    pub uses_this: bool,
    /// Calls something other than a locator or a state read.
    pub calls_other: bool,
    /// The bindings those reads are made on, which must be pages or locators.
    pub read_roots: Vec<SymbolId>,
}

impl ContainerReferences {
    pub fn extend(&mut self, other: Self) {
        self.bindings.extend(other.bindings);
        self.uses_this |= other.uses_this;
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
        facts: ContainerFacts {
            trial,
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
}

impl<'ast> Visit<'ast> for References<'_, '_, 'ast> {
    fn visit_call_expression(&mut self, call: &CallExpression<'ast>) {
        match read_root(call) {
            Some(ReadRoot::Field) => {}
            Some(ReadRoot::Name(id)) => match self.syntax.symbol(id) {
                Some(symbol) => self.facts.references.read_roots.push(symbol),
                None => self.facts.references.calls_other = true,
            },
            None => self.facts.references.calls_other = true,
        }
        let Some(receiver) = self.direct_locator_receiver(call) else {
            oxc_ast_visit::walk::walk_call_expression(self, call);
            return;
        };
        self.facts.references.bindings.push(receiver);
        self.facts.locator_receivers.push(receiver);
        if self.operation_depth != 0 {
            self.facts.operations.bindings.push(receiver);
        }
        self.operation_depth += 1;
        for argument in &call.arguments {
            self.visit_argument(argument);
        }
        self.operation_depth -= 1;
    }

    fn enter_node(&mut self, kind: AstKind<'ast>) {
        if is_operation(kind) {
            self.operation_depth += 1;
        }
        match kind {
            AstKind::IdentifierReference(id) => {
                if let Some(symbol) = self.syntax.symbol(id) {
                    self.facts.references.bindings.push(symbol);
                    if self.operation_depth != 0 {
                        self.facts.operations.bindings.push(symbol);
                    }
                }
            }
            AstKind::ThisExpression(_) => {
                self.facts.references.uses_this = true;
                self.facts.operations.uses_this |= self.operation_depth != 0;
            }
            _ => {}
        }
    }

    fn leave_node(&mut self, kind: AstKind<'ast>) {
        if is_operation(kind) {
            self.operation_depth -= 1;
        }
    }
}

impl<'ast> References<'_, '_, 'ast> {
    fn direct_locator_receiver(&self, call: &CallExpression<'ast>) -> Option<SymbolId> {
        let Expression::StaticMemberExpression(member) = call.callee.get_inner_expression() else {
            return None;
        };
        if call.optional || member.optional || !LOCATORS.contains(&member.property.name.as_str()) {
            return None;
        }
        let Expression::Identifier(receiver) = member.object.get_inner_expression() else {
            return None;
        };
        self.syntax.symbol(receiver)
    }
}

const READS: &[&str] = &[
    "count",
    "getAttribute",
    "innerText",
    "inputValue",
    "isChecked",
    "isDisabled",
    "isEditable",
    "isEnabled",
    "isHidden",
    "isVisible",
    "textContent",
    "url",
];

enum ReadRoot<'a, 'ast> {
    Name(&'a IdentifierReference<'ast>),
    /// A field of `this`, such as a page object's locator.
    Field,
}

/// What a locator or state read is made on; `None` for any other call.
fn read_root<'a, 'ast>(call: &'a CallExpression<'ast>) -> Option<ReadRoot<'a, 'ast>> {
    let Expression::StaticMemberExpression(member) = call.callee.get_inner_expression() else {
        return None;
    };
    let name = member.property.name.as_str();
    if !READS.contains(&name) && !LOCATORS.contains(&name) {
        return None;
    }
    let mut receiver = member.object.get_inner_expression();
    let mut through_field = false;
    loop {
        receiver = match receiver {
            Expression::Identifier(id) => return Some(ReadRoot::Name(id)),
            Expression::ThisExpression(_) => return through_field.then_some(ReadRoot::Field),
            Expression::StaticMemberExpression(member) => {
                through_field = true;
                member.object.get_inner_expression()
            }
            Expression::CallExpression(call) => {
                let Expression::StaticMemberExpression(member) = call.callee.get_inner_expression()
                else {
                    return None;
                };
                if !LOCATORS.contains(&member.property.name.as_str()) {
                    return None;
                }
                member.object.get_inner_expression()
            }
            _ => return None,
        };
    }
}

fn is_operation(kind: AstKind<'_>) -> bool {
    matches!(
        kind,
        AstKind::CallExpression(_)
            | AstKind::NewExpression(_)
            | AstKind::AwaitExpression(_)
            | AstKind::TaggedTemplateExpression(_)
            | AstKind::StaticMemberExpression(_)
            | AstKind::ComputedMemberExpression(_)
    )
}
