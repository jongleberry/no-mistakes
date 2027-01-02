use super::bindings::Binding;
use super::paths::{decode_module_url_path, static_string};
use super::{ResourceCall, ResourceCallKind, ResourcePath, ResourcePathBase, ResourceVisitor};
use oxc_ast::ast::{Argument, CallExpression, Expression, NewExpression};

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
            .read_arguments
            .iter()
            .any(|read| read.contains_inclusive(new.span))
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
        self.push_url(kind, path, new.span.start);
    }

    pub(super) fn record_import_meta_resolve(&mut self, call: &CallExpression<'_>) {
        let Expression::StaticMemberExpression(member) = &call.callee else {
            return;
        };
        if member.property.name != "resolve" || !matches!(member.object, Expression::ImportMeta(_))
        {
            return;
        }
        // Node ignores extra arguments unless experimental parent resolution is enabled.
        let Some(argument) = call.arguments.first() else {
            return;
        };
        // Unlike new URL, a bare specifier names a package, even beside a matching file.
        let Some(value) = static_string(argument)
            .filter(|s| s.starts_with("./") || s.starts_with("../"))
            .and_then(|s| decode_module_url_path(&s))
            .filter(|s| names_relative_file(s))
        else {
            return;
        };
        let path = ResourcePath {
            value,
            base: ResourcePathBase::SourceModule,
        };
        self.push_url(ResourceCallKind::ModuleUrl, path, call.span.start);
    }

    pub(super) fn push_url(&mut self, kind: ResourceCallKind, path: ResourcePath, start: u32) {
        self.facts.calls.push(ResourceCall {
            url_start: Some(start),
            kind,
            path,
            cwd: None,
            line: crate::text::byte_offset_to_line(self.source, start as usize) as usize,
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
pub(super) fn names_relative_file(path: &str) -> bool {
    let first = path.split('/').next().unwrap_or_default();
    let last = path.rsplit('/').next().unwrap_or_default();
    !path.starts_with(['/', '\\']) && !first.contains(':') && !matches!(last, "" | "." | "..")
}
