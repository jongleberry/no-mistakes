//! Where a file declares a worker: `new Worker`, `extends Worker`, `@Processor`.
use super::QueueVisitor;
use crate::class_worker::{class_worker, is_processor, ClassWorker, PROCESSOR_PACKAGE};
use crate::extract_helpers::literal_or_import;
use crate::extract_model::{ProcessorModule, QueueLibrary, WorkerSite};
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
        if let Some(factory) = self
            .current_factory()
            .filter(|_| self.forwards_worker(&new_expr.arguments))
            .map(|factory| factory.name.clone())
        {
            self.facts
                .forwarding
                .workers
                .insert(line_number(self.source, start), factory);
        }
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
                let index = self.push_worker(
                    decorator.span.start,
                    name,
                    None,
                    process.is_some(),
                    true,
                    None,
                );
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
        let (specifier, local_processor) = arguments
            .get(1)
            .map(|arg| self.processor_module(arg, start))
            .unwrap_or((None, false));
        let library = self.worker_constructor_library(callee);
        let broadcast = self.is_broadcast_worker_constructor(callee);
        let index = self.push_worker(start, name, specifier, local_processor, class, library);
        if broadcast {
            let filter = self.broadcast_subject_filter(arguments);
            let worker = &mut self.facts.workers[index];
            worker.broadcast = true;
            worker.subjects = filter.subjects;
            worker.subject_imports = filter.imports;
            worker.subjects_unreadable = filter.unreadable;
        }
        if let Some(arg) = arguments.get(1) {
            self.note_constructor_rate_limit_processor(callee, arg, index);
            let span: Span = arg.span();
            self.processor_spans.push((span.start, span.end, start));
        }
    }

    fn push_worker(
        &mut self,
        start: u32,
        (queue_name, queue_name_import): Name,
        processor_specifier: Option<ProcessorModule>,
        local_processor: bool,
        class_worker: bool,
        library: Option<QueueLibrary>,
    ) -> usize {
        self.facts.workers.push(WorkerSite {
            file: self.path.to_path_buf(),
            library,
            line: line_number(self.source, start),
            queue_name,
            queue_name_import,
            broadcast: false,
            subjects: Vec::new(),
            subject_imports: Vec::new(),
            subjects_unreadable: false,
            sweep_calls: Vec::new(),
            wildcard: true,
            local_processor,
            dispatch_read: false,
            dispatch_uncertain: false,
            jobs: Vec::new(),
            job_imports: Vec::new(),
            dynamic_dispatch: false,
            processor_specifier,
            processor_file: None,
            class_worker,
        });
        let index = self.facts.workers.len() - 1;
        self.worker_rate_limit.note_worker_span(start, index);
        index
    }

    fn worker_constructor_library(&self, callee: &Expression<'a>) -> Option<QueueLibrary> {
        if let Some((source, _)) = self.requires.resolve(callee) {
            return QueueLibrary::source(&source);
        }
        if let Some(source) =
            crate::extract_worker_rate_limit::namespace_worker_constructor_source(self, callee)
        {
            return QueueLibrary::source(source);
        }
        let Expression::Identifier(id) = callee.get_inner_expression() else {
            return None;
        };
        self.facts
            .imports
            .iter()
            .find(|import| {
                import.local == id.name.as_str()
                    && crate::extract_helpers::is_worker_class(&import.source, &import.imported)
            })
            .and_then(|import| QueueLibrary::source(&import.source))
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
}
