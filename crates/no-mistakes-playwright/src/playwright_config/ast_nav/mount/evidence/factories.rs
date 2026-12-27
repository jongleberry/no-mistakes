use super::Evidence;
use oxc_ast::ast::{Expression, Function, FunctionBody, Statement};
use oxc_ast_visit::Visit;

pub(super) type Functions<'a> = std::collections::BTreeMap<String, &'a Function<'a>>;

pub(super) fn collect<'a>(statements: &'a [Statement<'a>], functions: &mut Functions<'a>) {
    for statement in statements {
        if let Statement::FunctionDeclaration(function) = statement {
            if let Some(id) = &function.id {
                functions.insert(id.name.to_string(), function);
            }
        }
    }
}

impl Evidence<'_, '_> {
    pub(super) fn declared(&self, name: &str) -> Option<u32> {
        if let Some(function) = self.functions.get(name) {
            return self.block(function.body.as_deref()?);
        }
        let function = super::super::declarations::find(self.program, Some(name))?;
        self.block(function.body.as_deref()?)
    }
}

impl<'a> Evidence<'_, 'a> {
    pub(super) fn expand<'v>(
        &self,
        expr: &'v Expression<'a>,
        pending: &mut Vec<&'v Expression<'a>>,
        keys: &[Option<String>],
    ) -> Option<u32> {
        if let Expression::CallExpression(call) = expr {
            let args = super::super::arguments::values(call, self.bindings, self.written);
            let factory = super::super::calls::parameters(
                self.program,
                self.bindings,
                call,
                &args.values,
                self.written,
                Some(&self.functions),
            );
            if args.uncertain(factory) {
                return Some(call.span.start);
            }
            if let Some(params) = factory {
                if self.active.contains(&call.span.end) || self.active.len() >= 32 {
                    return None;
                }
                let mut bindings = self.bindings.clone();
                super::super::calls::bind_arguments(
                    &mut bindings,
                    params,
                    &args.values,
                    self.written,
                );
                let mut child = Evidence::new(self.program, &bindings, self.written);
                child.active.clone_from(&self.active);
                child.active.insert(call.span.end);
                child.functions.clone_from(&self.functions);
                return child.at(&call.callee, keys);
            }
        }
        super::results::expand(expr, pending);
        None
    }

    /// Each branch has its own locals. Calls can refer back to a factory
    /// through an alias, so stop when the same body is already being read.
    pub(in super::super) fn block(&self, body: &FunctionBody<'a>) -> Option<u32> {
        self.selected_block(body, &[])
    }

    pub(super) fn selected_block(
        &self,
        body: &FunctionBody<'a>,
        keys: &[Option<String>],
    ) -> Option<u32> {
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
        child.functions.clone_from(&self.functions);
        collect(&body.statements, &mut child.functions);
        child.active.insert(body.span.start);
        child.return_keys = keys.to_vec();
        child.visit_function_body(body);
        child.location
    }
}
