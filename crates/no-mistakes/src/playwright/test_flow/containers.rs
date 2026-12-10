use super::syntax::Syntax;
use oxc_ast::{ast::Expression, AstKind};
use oxc_ast_visit::Visit;
use oxc_semantic::SymbolId;

#[derive(Default)]
pub(crate) struct ContainerFacts {
    pub(crate) references: ContainerReferences,
    pub(crate) operations: ContainerReferences,
    pub(crate) trial: bool,
}

#[derive(Default)]
pub(crate) struct ContainerReferences {
    pub(crate) bindings: Vec<SymbolId>,
    pub(crate) uses_this: bool,
}

// An object or array can carry fixtures without providing a stable sequence
// of Playwright effects. Record references without evaluating its contents.
pub(super) fn collect<'ast>(
    syntax: &Syntax<'_, 'ast>,
    expression: &Expression<'ast>,
    trial: bool,
) -> ContainerFacts {
    let mut visitor = References {
        syntax,
        operation_depth: 0,
        facts: ContainerFacts {
            trial,
            ..ContainerFacts::default()
        },
    };
    visitor.visit_expression(expression);
    visitor.facts
}

struct References<'a, 'b, 'ast> {
    syntax: &'a Syntax<'b, 'ast>,
    facts: ContainerFacts,
    operation_depth: usize,
}

impl<'ast> Visit<'ast> for References<'_, '_, 'ast> {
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
