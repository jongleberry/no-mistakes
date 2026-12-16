use super::literals::unwrap_ast;
use oxc_ast::ast::{
    BindingIdentifier, BindingPattern, Expression, ImportDeclarationSpecifier, ModuleExportName,
    Program, Statement,
};
use oxc_ast_visit::Visit;
use rustc_hash::{FxHashMap, FxHashSet};

// Only credit an unambiguous timer binding. A local declaration, even later
// in the source, can shadow the import or the built-in inside a callback.
#[derive(Default)]
pub(crate) struct Timers {
    bindings: FxHashSet<String>,
    imports: FxHashSet<u32>,
    references: FxHashMap<u32, u32>,
}

impl<'a> Visit<'a> for Timers {
    fn visit_binding_identifier(&mut self, id: &BindingIdentifier<'a>) {
        self.bindings.insert(id.name.to_string());
    }
}

impl Timers {
    pub fn collect(program: &Program<'_>) -> Self {
        let mut timers = Self::default();
        for stmt in &program.body {
            if let Statement::ImportDeclaration(decl) = stmt {
                if matches!(
                    decl.source.value.as_str(),
                    Some("node:timers/promises" | "timers/promises")
                ) {
                    for spec in decl.specifiers.iter().flatten() {
                        if let ImportDeclarationSpecifier::ImportSpecifier(named) = spec {
                            if matches!(&named.imported, ModuleExportName::IdentifierName(id) if id.name == "setTimeout")
                            {
                                timers.imports.insert(named.local.span.start);
                            }
                        }
                    }
                    continue;
                }
            }
            timers.visit_statement(stmt);
        }
        if !timers.imports.is_empty() || program.source_text.contains("undefined") {
            timers.references = no_mistakes_ts_facts::ast::value_binding_spans(program);
        }
        timers
    }

    pub fn global_undefined(&self, id: &oxc_ast::ast::IdentifierReference<'_>) -> bool {
        id.name == "undefined" && !self.references.contains_key(&id.span.start)
    }

    pub fn delayed(&self, expr: &Expression<'_>) -> bool {
        let Expression::AwaitExpression(wait) = unwrap_ast(expr) else {
            return false;
        };
        match unwrap_ast(&wait.argument) {
            Expression::CallExpression(call) => {
                matches!(&call.callee, Expression::Identifier(id)
                    if self.references.get(&id.span.start).is_some_and(|binding| self.imports.contains(binding)))
            }
            Expression::NewExpression(new)
                if matches!(&new.callee, Expression::Identifier(id) if id.name == "Promise")
                    && !self.bindings.contains("Promise")
                    && !self.bindings.contains("setTimeout") =>
            {
                let Some(Expression::ArrowFunctionExpression(executor)) =
                    new.arguments.first().and_then(|a| a.as_expression())
                else {
                    return false;
                };
                let Some(BindingPattern::BindingIdentifier(resolve)) =
                    executor.params.items.first().map(|p| &p.pattern)
                else {
                    return false;
                };
                matches!(executor.body.as_expression(), Some(Expression::CallExpression(call))
                    if matches!(&call.callee, Expression::Identifier(id) if id.name == "setTimeout")
                    && matches!(call.arguments.first().and_then(|a| a.as_expression()), Some(Expression::Identifier(id)) if id.name == resolve.name))
            }
            _ => false,
        }
    }
}
