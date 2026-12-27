use super::super::{execution, ContainerFacts, ContainerReferences, Syntax};
use super::{Expression, ObjectMethodKind, ObjectPropertyKind, References};
// A getter is deferred at object creation, but its body executes on a read.
// Collect its calls separately so returning or storing a function stays inert.
pub(in crate::test_flow::containers) fn getters<'ast>(
    syntax: &Syntax<'_, 'ast>,
    expr: &Expression<'ast>,
) -> Option<Box<ContainerReferences>> {
    use oxc_ast_visit::Visit;
    let Expression::ObjectExpression(object) = expr else {
        return None;
    };
    let mut visitor = References {
        syntax,
        facts: ContainerFacts::default(),
        operation_depth: 0,
        await_depth: 0,
        execution: execution::Execution::default(),
    };
    for property in super::effective_accessors(&object.properties) {
        if let ObjectPropertyKind::MethodProperty(method) = property {
            if method.kind == ObjectMethodKind::Get {
                if let Some(body) = &method.value.body {
                    visitor.visit_function_body(body);
                }
            }
        }
    }
    let refs = visitor.facts.operations;
    (refs.invokes_inline || !refs.invoked_bindings.is_empty()).then(|| Box::new(refs))
}
