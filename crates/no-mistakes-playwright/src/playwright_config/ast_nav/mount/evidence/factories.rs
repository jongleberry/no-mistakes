use super::Evidence;
use oxc_ast::ast::FunctionBody;
use oxc_ast_visit::Visit;

impl Evidence<'_, '_> {
    pub(super) fn declared(&self, name: &str) -> Option<u32> {
        let function = super::super::declarations::find(self.program, Some(name))?;
        self.block(function.body.as_deref()?)
    }
}

impl<'a> Evidence<'_, 'a> {
    /// Each branch has its own locals. Calls can refer back to a factory
    /// through an alias, so stop when the same body is already being read.
    pub(in super::super) fn block(&self, body: &FunctionBody<'a>) -> Option<u32> {
        if self.active.contains(&body.span.start) || self.active.len() >= 32 {
            return None;
        }
        // A local selection needs the initializer itself, not just whether
        // its outer object contains a mount. Keep these bindings block-local.
        let mut bindings = self.bindings.clone();
        super::super::patterns::collect(&body.statements, &mut bindings);
        let mut written = self.written.clone();
        written.unknown_patterns(&body.statements, &bindings);
        let mut child = Evidence::new(self.program, &bindings, &written);
        child.locals.clone_from(&self.locals);
        child.changes.clone_from(&self.changes);
        child.active.clone_from(&self.active);
        child.active.insert(body.span.start);
        child.visit_function_body(body);
        child.location
    }
}
