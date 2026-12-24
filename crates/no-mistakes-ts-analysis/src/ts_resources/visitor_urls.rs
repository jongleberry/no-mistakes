use super::bindings::Binding;
use super::{ResourceCall, ResourceCallKind, ResourceVisitor};
use oxc_ast::ast::{Argument, Expression, NewExpression};

impl ResourceVisitor<'_> {
    /// Records `new URL("./file", import.meta.url)`, which names a file next to
    /// the module. A URL that a recognized file read already takes keeps that
    /// read's record, so an uncalled read stays pruned.
    pub(super) fn record_module_url(&mut self, new: &NewExpression<'_>) {
        if self.is_worker_constructor(&new.callee) {
            if let Some(Argument::NewExpression(url)) = new.arguments.first() {
                self.worker_url = Some(url.span.start);
            }
            return;
        }
        if self
            .read_argument
            .is_some_and(|read| read.contains_inclusive(new.span))
        {
            return;
        }
        let Some(path) = self
            .static_new_module_url(new)
            .filter(|path| names_relative_file(&path.value))
        else {
            return;
        };
        let kind = if self.worker_url == Some(new.span.start) {
            ResourceCallKind::WorkerUrl
        } else {
            ResourceCallKind::ModuleUrl
        };
        self.facts.calls.push(ResourceCall {
            kind,
            path,
            cwd: None,
            line: crate::text::byte_offset_to_line(self.source, new.span.start as usize) as usize,
            function_scope: self.current_scope(),
            function_scope_id: self.current_scope_id(),
        });
    }

    fn is_worker_constructor(&self, callee: &Expression<'_>) -> bool {
        let Expression::Identifier(callee) = callee else {
            return false;
        };
        let name = callee.name.as_str();
        match self.binding(name) {
            Some(binding) => binding == Binding::WorkerConstructor,
            None => matches!(name, "Worker" | "SharedWorker") && !self.is_shadowed(name),
        }
    }
}

/// Leaves out what a base URL does not make a file beside the module: another
/// scheme, a root path, the module itself, and a directory.
fn names_relative_file(path: &str) -> bool {
    let first = path.split('/').next().unwrap_or_default();
    let last = path.rsplit('/').next().unwrap_or_default();
    !path.starts_with(['/', '\\']) && !first.contains(':') && !matches!(last, "" | "." | "..")
}
