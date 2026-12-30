use super::literals::unwrap_ast;
use oxc_ast::ast::{BindingPattern, Expression, Statement};
#[derive(Default)]
pub(crate) struct Timers {
    bindings: std::sync::Arc<rustc_hash::FxHashMap<u32, u32>>,
    imports: rustc_hash::FxHashSet<u32>,
}

impl Timers {
    pub(super) fn collect(
        program: &oxc_ast::ast::Program<'_>,
        bindings: std::sync::Arc<rustc_hash::FxHashMap<u32, u32>>,
    ) -> Self {
        use oxc_ast::ast::{ImportDeclarationSpecifier, ModuleExportName};
        let mut imports = rustc_hash::FxHashSet::default();
        for stmt in &program.body {
            let Statement::ImportDeclaration(decl) = stmt else {
                continue;
            };
            if !matches!(
                decl.source.value.as_str(),
                Some("node:timers/promises" | "timers/promises")
            ) {
                continue;
            }
            for spec in decl.specifiers.iter().flatten() {
                if let ImportDeclarationSpecifier::ImportSpecifier(named) = spec {
                    if matches!(&named.imported, ModuleExportName::IdentifierName(id) if id.name == "setTimeout")
                    {
                        imports.insert(named.local.span.start);
                    }
                }
            }
        }
        Self { bindings, imports }
    }

    pub(crate) fn declaration(&self, id: &oxc_ast::ast::IdentifierReference<'_>) -> Option<u32> {
        self.bindings.get(&id.span.start).copied()
    }

    pub(crate) fn binding_at(&self, start: u32) -> Option<u32> {
        self.bindings.get(&start).copied()
    }

    pub(crate) fn binding_id(&self, decl_start: u32) -> u32 {
        self.bindings
            .get(&decl_start)
            .copied()
            .unwrap_or(decl_start)
    }

    pub(crate) fn same_binding_at(&self, start: usize, binding: u32) -> bool {
        u32::try_from(start).is_ok_and(|offset| self.bindings.get(&offset) == Some(&binding))
    }

    pub fn global_undefined(&self, id: &oxc_ast::ast::IdentifierReference<'_>) -> bool {
        id.name == "undefined" && !self.bindings.contains_key(&id.span.start)
    }

    pub(super) fn awaited(&self, expression: &Expression<'_>) -> bool {
        let Expression::AwaitExpression(wait) = unwrap_ast(expression) else {
            return false;
        };
        if let Expression::NewExpression(promise) = unwrap_ast(&wait.argument) {
            if !matches!(&promise.callee, Expression::Identifier(id) if id.name == "Promise" && !self.bindings.contains_key(&id.span.start))
            {
                return false;
            }
            let Some(Expression::ArrowFunctionExpression(callback)) = promise
                .arguments
                .first()
                .and_then(|arg| arg.as_expression())
            else {
                return false;
            };
            let Some(BindingPattern::BindingIdentifier(resolve)) =
                callback.params.items.first().map(|p| &p.pattern)
            else {
                return false;
            };
            return matches!(callback.body.as_expression(), Some(Expression::CallExpression(call))
                if matches!(&call.callee, Expression::Identifier(id) if id.name == "setTimeout" && !self.bindings.contains_key(&id.span.start))
                    && matches!(call.arguments.first().and_then(|arg| arg.as_expression()),
                        Some(Expression::Identifier(id)) if id.name == resolve.name));
        }
        let Expression::CallExpression(call) = unwrap_ast(&wait.argument) else {
            return false;
        };
        // Resolve the callee at its use, including local bindings declared later.
        matches!(&call.callee, Expression::Identifier(id)
            if self.bindings.get(&id.span.start).is_some_and(|binding| self.imports.contains(binding)))
    }

    pub(super) fn global(&self, expr: &Expression<'_>, name: &str) -> bool {
        matches!(expr,Expression::Identifier(id) if id.name==name && self.declaration(id).is_none())
    }
}
