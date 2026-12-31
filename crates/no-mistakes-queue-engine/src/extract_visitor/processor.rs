use super::QueueVisitor;
use crate::extract_helpers::processor_path;
use crate::extract_job_id::referenced_symbol;
use crate::extract_model::ProcessorModule;
use crate::source::line_number;
use oxc_ast::ast::{Argument, CallExpression, Expression};
use oxc_span::GetSpan;

mod alternatives;
pub(crate) use alternatives::arms;
mod wrappers;
pub(crate) use wrappers::ProcessorBindings;

impl<'a> QueueVisitor<'a> {
    /// Reads the processor argument. The boolean marks a local callable or a choice, including imported arms.
    pub(crate) fn processor_module(
        &mut self,
        arg: &Argument<'a>,
        worker_start: u32,
    ) -> (Option<ProcessorModule>, bool) {
        let expr = arg.as_expression().map(Expression::get_inner_expression);
        if let Some((source, name)) = expr.and_then(|expr| self.requires.resolve(expr)) {
            let export = if name == "*" { "default".into() } else { name };
            return (
                Some(ProcessorModule {
                    source,
                    export: Some(export),
                }),
                false,
            );
        }
        // Without semantic scope data, the pre-pass can still prove that
        // this identifier names one local callable owned by this worker.
        if self.scoping.is_none()
            && matches!(expr, Some(Expression::Identifier(_)))
            && self
                .processor_spans
                .iter()
                .any(|span| span.2 == worker_start)
        {
            return (None, true);
        }
        if expr.is_some_and(|expr| self.identity_callback(expr)) {
            return (None, true);
        }
        let expr = match expr {
            Some(Expression::Identifier(id)) => referenced_symbol(self, id)
                .and_then(|symbol| self.processor_consts.values.get(&symbol).copied())
                .or(expr),
            _ => expr,
        };
        if expr.is_some_and(|expr| {
            self.note_alternatives(expr, worker_start) || self.local_function(expr)
        }) {
            return (None, true);
        }
        let module = expr.and_then(|expr| self.module_reference(expr));
        if module.is_none() {
            if matches!(expr, Some(Expression::CallExpression(call)) if self.discards_callback(call))
            {
                self.workers.discarded_callbacks.insert(worker_start);
            }
            self.facts
                .unresolved_processor_paths
                .push(crate::facts::UnresolvedProcessorPath {
                    worker_line: line_number(self.source, worker_start),
                    argument_line: line_number(self.source, arg.span().start),
                });
        }
        (module, false)
    }

    fn local_function(&self, expr: &Expression<'_>) -> bool {
        if let (Expression::Identifier(id), Some(scope)) = (expr, self.scoping) {
            return referenced_symbol(self, id)
                .is_some_and(|symbol| scope.symbol_flags(symbol).is_function());
        }
        expr.is_function()
    }

    fn module_reference(&self, expr: &Expression<'_>) -> Option<ProcessorModule> {
        let source = match expr {
            Expression::TemplateLiteral(template) => processor_path(template, self.scoping)?,
            Expression::CallExpression(call) => self.joined_path(call)?,
            _ => return self.imported_processor(expr),
        };
        Some(ProcessorModule {
            source,
            export: Some("default".into()),
        })
    }

    fn imported_processor(&self, expr: &Expression<'_>) -> Option<ProcessorModule> {
        let mut root = expr;
        while let Expression::StaticMemberExpression(member) = root {
            root = member.object.get_inner_expression();
        }
        let Expression::Identifier(id) = root else {
            return None;
        };
        // A parameter or local can shadow either form of import.
        if self.scoping.is_some_and(|scope| {
            referenced_symbol(self, id).is_none_or(|symbol| !scope.symbol_flags(symbol).is_import())
        }) {
            return None;
        }
        if matches!(expr, Expression::Identifier(_)) {
            if let Some(import) = self
                .facts
                .imports
                .iter()
                .find(|i| i.local == id.name.as_str())
            {
                return Some(ProcessorModule {
                    source: import.source.clone(),
                    export: Some(import.imported.clone()),
                });
            }
        }
        let source = self.namespace_imports.get(id.name.as_str())?.clone();
        let export = match expr {
            Expression::StaticMemberExpression(member)
                if matches!(
                    member.object.get_inner_expression(),
                    Expression::Identifier(_)
                ) =>
            {
                Some(member.property.name.to_string())
            }
            _ => None,
        };
        Some(ProcessorModule { source, export })
    }

    fn joined_path(&self, call: &CallExpression<'_>) -> Option<String> {
        let Expression::StaticMemberExpression(member) = &call.callee else {
            return None;
        };
        let Expression::Identifier(path) = &member.object else {
            return None;
        };
        let [Argument::Identifier(base), Argument::StringLiteral(file)] = call.arguments.as_slice()
        else {
            return None;
        };
        let scope = self.scoping?;
        let symbol = referenced_symbol(self, path)?;
        if member.property.name != "join"
            || !scope.symbol_flags(symbol).is_import()
            || base.name != "__dirname"
            || scope
                .get_reference(base.reference_id.get()?)
                .symbol_id()
                .is_some()
            || !self.facts.imports.iter().any(|i| {
                i.local == path.name.as_str()
                    && i.imported == "default"
                    && matches!(i.source.as_str(), "path" | "node:path")
            })
        {
            return None;
        }
        Some(format!("./{}", no_mistakes_ts_facts::ast::js_literal(file)))
    }
}
