//! Where a file declares a worker: `new Worker`, `extends Worker`, `@Processor`.
use super::QueueVisitor;
use crate::class_worker::{class_worker, ClassWorker};
use crate::extract_model::{ProcessorModule, QueueLibrary, WorkerSite};
use crate::source::line_number;
use oxc_ast::ast::{Argument, Class, Expression, NewExpression};
use oxc_span::{GetSpan, Span};

/// The queue a worker names: a readable name, or an import that holds it.
type Name = (Option<String>, Option<String>);

impl<'a> QueueVisitor<'a> {
    pub(super) fn note_constructed_worker(&mut self, new_expr: &NewExpression<'a>) {
        if !self.is_worker_constructor(&new_expr.callee) {
            self.pending_subscriber(
                &new_expr.callee,
                &new_expr.arguments,
                new_expr.span.start,
                false,
            );
            return;
        }
        let index = self.note_worker(
            &new_expr.callee,
            &new_expr.arguments,
            new_expr.span.start,
            false,
        );
        if let Some(factory) = self.worker_factory(&new_expr.arguments) {
            factory.record(&mut self.facts, index);
        }
    }

    pub(super) fn worker_factory(
        &self,
        arguments: &[Argument<'_>],
    ) -> Option<crate::publishers::Factory> {
        let owner = self.current_factory()?;
        let parameter = if super::broadcast::spread_before_options(arguments) {
            None
        } else {
            self.forwarded_parameter_index(arguments.get(2).and_then(Argument::as_expression))
        };
        Some(crate::publishers::Factory {
            name: owner.name.clone(),
            forwards: self.forwards_worker(arguments),
            parameter,
            defaulted: parameter == Some(2) && owner.options_default,
        })
    }

    /// Records a class that declares a worker, before its body is walked.
    pub(crate) fn note_class_worker(&mut self, class: &Class<'a>) {
        let shape = class_worker(
            class,
            |heritage| {
                self.is_worker_constructor(heritage) || self.project_import(heritage).is_some()
            },
            |callee| self.is_nest_processor(callee),
        );
        match shape {
            Some(ClassWorker::Extends {
                heritage,
                super_call: Some(call),
            }) => {
                if self.is_worker_constructor(heritage) {
                    self.note_worker(heritage, &call.arguments, call.span.start, true);
                } else {
                    self.pending_subscriber(heritage, &call.arguments, call.span.start, true);
                }
            }
            Some(ClassWorker::Extends { heritage, .. }) => {
                if self.is_worker_constructor(heritage) {
                    self.note_worker(heritage, &[], class.span.start, true);
                }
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
    ) -> usize {
        let name = arguments
            .first()
            .map(|arg| self.resolve_queue_name_arg(arg))
            .unwrap_or((None, None));
        let (specifier, local_processor) = arguments
            .get(1)
            .map(|arg| self.processor_module(arg, start))
            .unwrap_or((None, false));
        let library = self.worker_constructor_library(callee);
        let broadcast = self.is_broadcast_constructor(callee, "BroadcastWorker");
        let index = self.push_worker(start, name, specifier, local_processor, class, library);
        self.note_worker_member(index, arguments);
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
        index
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
        let worker = self.worker_site(
            start,
            (queue_name, queue_name_import),
            processor_specifier,
            local_processor,
            class_worker,
            library,
        );
        self.facts.workers.push(worker);
        let index = self.facts.workers.len() - 1;
        self.worker_rate_limit.note_worker_span(start, index);
        index
    }

    pub(super) fn worker_site(
        &self,
        start: u32,
        (queue_name, queue_name_import): Name,
        processor_specifier: Option<ProcessorModule>,
        local_processor: bool,
        class_worker: bool,
        library: Option<QueueLibrary>,
    ) -> WorkerSite {
        WorkerSite {
            file: self.path.to_path_buf(),
            library,
            line: line_number(self.source, start),
            queue_name,
            queue_name_import,
            broadcast: false,
            broadcast_uncertain: false,
            worker_factory: None,
            broadcast_options_parameter: None,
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
        }
    }
}
