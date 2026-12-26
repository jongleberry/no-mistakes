use super::Evidence;
use oxc_ast::ast::{Declaration, FunctionBody, Statement};
use oxc_ast_visit::Visit;

impl Evidence<'_, '_> {
    pub(super) fn declared(&self, name: &str) -> Option<u32> {
        self.program.body.iter().find_map(|statement| {
            let function = match statement {
                Statement::FunctionDeclaration(function) => function,
                Statement::ExportDeclaration(export) => {
                    let Declaration::FunctionDeclaration(function) = &export.declaration else {
                        return None;
                    };
                    function
                }
                _ => return None,
            };
            if function.id.as_ref()?.name != name {
                return None;
            }
            self.block(function.body.as_deref()?)
        })
    }
}

impl<'a> Evidence<'_, 'a> {
    /// Each branch has its own locals. Calls can refer back to a factory
    /// through an alias, so stop when the same body is already being read.
    pub(super) fn block(&self, body: &FunctionBody<'a>) -> Option<u32> {
        if self.active.contains(&body.span.start) || self.active.len() >= 32 {
            return None;
        }
        let mut child = Self::new(self.program, self.bindings, self.written);
        child.locals.clone_from(&self.locals);
        child.active.clone_from(&self.active);
        child.active.insert(body.span.start);
        child.visit_function_body(body);
        child.location
    }
}
