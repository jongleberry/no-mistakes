//! Where a file declares a worker: `new Worker`, `extends Worker`, `@Processor`.
use super::QueueVisitor;
use crate::class_worker::{class_worker, is_processor, ClassWorker, PROCESSOR_PACKAGE};
use crate::extract_helpers::{literal_or_import, processor_specifier};
use crate::extract_model::WorkerSite;
use crate::source::line_number;
use no_mistakes_ts_facts::syntax_helpers::static_property_key_name;
use oxc_ast::ast::{
    Argument, CallExpression, Class, Expression, NewExpression, ObjectPropertyKind,
};
use oxc_span::{GetSpan, Span};

/// The queue a worker names: a readable name, or an import that holds it.
type Name = (Option<String>, Option<String>);

impl<'a> QueueVisitor<'a> {
    pub(super) fn note_constructed_worker(&mut self, new_expr: &NewExpression<'a>) {
        if !self.is_worker_constructor(&new_expr.callee) {
            return;
        }
        let start = new_expr.span.start;
        self.note_worker(&new_expr.callee, &new_expr.arguments, start, false);
    }

    /// Records a class that declares a worker, before its body is walked.
    pub(crate) fn note_class_worker(&mut self, class: &Class<'a>) {
        let shape = class_worker(
            class,
            |heritage| self.is_worker_constructor(heritage),
            |callee| self.is_nest_processor(callee),
        );
        match shape {
            Some(ClassWorker::Extends {
                heritage,
                super_call: Some(call),
            }) => self.note_worker(heritage, &call.arguments, call.span.start, true),
            Some(ClassWorker::Extends { heritage, .. }) => {
                self.note_worker(heritage, &[], class.span.start, true);
            }
            Some(ClassWorker::Processor {
                decorator,
                arguments,
                process,
            }) => {
                let name = self.decorator_queue_name(arguments);
                let index = self.push_worker(decorator.span.start, name, None, true);
                if let Some(process) = process {
                    let span = process.span;
                    self.processor_spans
                        .push((span.start, span.end, decorator.span.start));
                    self.note_rate_limit_method(span.start, index);
                }
            }
            None => {}
        }
    }

    /// `arguments` are those of `new Worker(...)` or of its `super(...)`.
    fn note_worker(
        &mut self,
        callee: &Expression<'a>,
        arguments: &[Argument<'a>],
        start: u32,
        class: bool,
    ) {
        let name = arguments
            .first()
            .map(|arg| self.resolve_queue_name_arg(arg))
            .unwrap_or((None, None));
        let specifier = arguments
            .get(1)
            .and_then(Argument::as_expression)
            .and_then(|expr| self.processor_module(expr.get_inner_expression()));
        let index = self.push_worker(start, name, specifier, class);
        if let Some(arg) = arguments.get(1) {
            self.note_constructor_rate_limit_processor(callee, arg, index);
            let span: Span = arg.span();
            self.processor_spans.push((span.start, span.end, start));
        }
    }

    fn processor_module(&mut self, expr: &Expression<'_>) -> Option<String> {
        if let Expression::TemplateLiteral(template) = expr {
            let path = crate::extract_helpers::processor_path(template, self.scoping);
            if path.is_none() {
                self.facts
                    .unresolved_processor_paths
                    .push(line_number(self.source, template.span.start));
            }
            return path;
        }
        if let Expression::Identifier(id) = expr {
            let imports = &self.facts.imports;
            if let Some(import) = imports.iter().find(|i| i.local == id.name.as_str()) {
                return Some(import.source.clone());
            }
        }
        processor_specifier(expr, &self.namespace_imports)
    }

    fn push_worker(
        &mut self,
        start: u32,
        (queue_name, queue_name_import): Name,
        processor_specifier: Option<String>,
        class_worker: bool,
    ) -> usize {
        self.facts.workers.push(WorkerSite {
            file: self.path.to_path_buf(),
            line: line_number(self.source, start),
            queue_name,
            queue_name_import,
            sweep_calls: Vec::new(),
            wildcard: true,
            jobs: Vec::new(),
            processor_specifier,
            processor_file: None,
            class_worker,
        });
        let index = self.facts.workers.len() - 1;
        self.worker_rate_limit.note_worker_span(start, index);
        index
    }

    /// `@Processor("q")` or `@Processor({ name: "q" })`.
    fn decorator_queue_name(&mut self, decorator: &CallExpression<'_>) -> Name {
        let Some(first) = decorator
            .arguments
            .first()
            .and_then(Argument::as_expression)
        else {
            return (None, None);
        };
        let Expression::ObjectExpression(options) = first.get_inner_expression() else {
            return self.resolve_queue_name_expr(first);
        };
        let name = options.properties.iter().rev().find_map(|property| {
            let ObjectPropertyKind::ObjectProperty(property) = property else {
                return None;
            };
            (static_property_key_name(&property.key)? == "name").then_some(&property.value)
        });
        match name {
            Some(value) => self.resolve_queue_name_expr(value),
            None => literal_or_import(first, &self.const_strings, &self.facts.string_imports),
        }
    }

    fn is_nest_processor(&self, callee: &Expression<'_>) -> bool {
        is_processor(
            callee,
            |name| {
                self.facts.imports.iter().any(|import| {
                    import.local == name
                        && import.imported == "Processor"
                        && import.source == PROCESSOR_PACKAGE
                })
            },
            |name| {
                self.namespace_imports
                    .get(name)
                    .is_some_and(|source| source == PROCESSOR_PACKAGE)
            },
        )
    }

    /// Notes a call that hands on the job object; only a class worker counts it.
    pub(super) fn note_job_handed_on(&mut self, call: &CallExpression<'_>) {
        if !self.workers.inside() {
            return;
        }
        let handed_on = call
            .arguments
            .iter()
            .filter_map(Argument::as_expression)
            .any(|arg| self.tracks_job_object(arg.get_inner_expression()));
        if handed_on {
            self.workers.note_handed_on();
        }
    }
}
