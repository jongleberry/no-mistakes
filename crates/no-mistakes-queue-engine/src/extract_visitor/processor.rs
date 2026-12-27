use super::QueueVisitor;
use crate::extract_helpers::processor_path;
use crate::extract_job_id::referenced_symbol;
use crate::extract_model::ProcessorModule;
use crate::source::line_number;
use no_mistakes_ts_facts::fx::{FxHashMap, FxHashSet};
use oxc_ast::ast::{Argument, CallExpression, Expression};
use oxc_ast::ast::{BindingIdentifier, BindingPattern, Function, Statement};
use oxc_span::GetSpan;
use oxc_syntax::symbol::SymbolId;

#[derive(Default)]
pub(crate) struct ProcessorBindings<'a> {
    pub values: FxHashMap<SymbolId, &'a Expression<'a>>,
    identities: FxHashSet<SymbolId>,
}

impl ProcessorBindings<'_> {
    // Only a synchronous declaration returning its sole parameter unchanged
    // proves that the inline callback itself is the registered processor.
    pub(crate) fn note_identity(&mut self, func: &Function<'_>, id: &BindingIdentifier<'_>) {
        let (Some(symbol), Some(body), [param]) =
            (id.symbol_id.get(), &func.body, func.params.items.as_slice())
        else {
            return;
        };
        if func.r#async || func.generator || func.params.rest.is_some() {
            return;
        }
        let (BindingPattern::BindingIdentifier(input), [Statement::ReturnStatement(ret)]) =
            (&param.pattern, body.statements.as_slice())
        else {
            return;
        };
        if matches!(&ret.argument, Some(Expression::Identifier(value)) if value.name == input.name)
        {
            self.identities.insert(symbol);
        }
    }
}

impl<'a> QueueVisitor<'a> {
    /// Reads the processor argument. The boolean marks a body in this file.
    pub(crate) fn processor_module(
        &mut self,
        arg: &Argument<'a>,
        worker_start: u32,
    ) -> (Option<ProcessorModule>, bool) {
        let expr = arg.as_expression().map(Expression::get_inner_expression);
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
        if expr.is_some_and(|expr| self.local_function(expr)) {
            return (None, true);
        }
        let module = expr.and_then(|expr| self.module_reference(expr));
        if module.is_none() {
            self.facts
                .unresolved_processor_paths
                .push(crate::facts::UnresolvedProcessorPath {
                    worker_line: line_number(self.source, worker_start),
                    argument_line: line_number(self.source, arg.span().start),
                });
        }
        (module, false)
    }

    fn identity_callback(&self, expr: &Expression<'_>) -> bool {
        let (Expression::CallExpression(call), Some(scope)) = (expr, self.scoping) else {
            return false;
        };
        let (Expression::Identifier(id), [callback]) = (&call.callee, call.arguments.as_slice())
        else {
            return false;
        };
        callback
            .as_expression()
            .is_some_and(|arg| arg.get_inner_expression().is_function())
            && referenced_symbol(self, id).is_some_and(|symbol| {
                self.processor_consts.identities.contains(&symbol)
                    && !scope.symbol_is_mutated(symbol)
                    && scope.symbol_redeclarations(symbol).is_empty()
            })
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
