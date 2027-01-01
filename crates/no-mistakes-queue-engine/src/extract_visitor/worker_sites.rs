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
            self.pending_subscriber(new_expr);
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
        let index = self.note_worker(&new_expr.callee, &new_expr.arguments, start, false);
        if let Some(owner) = self.current_factory().map(|factory| factory.name.clone()) {
            self.facts.forwarding.constructors.insert(index, owner);
        }
        if self.facts.workers[index].broadcast
            && !super::broadcast::spread_before_options(&new_expr.arguments)
        {
            let options = new_expr.arguments.get(2).and_then(Argument::as_expression);
            if let Some(parameter) = self.forwarded_parameter_index(options) {
                if parameter == 2 && self.current_factory().is_some_and(|f| f.options_default) {
                    self.facts.publishers.default_options.push(index);
                }
                self.facts.workers[index].broadcast_options_parameter = Some(parameter);
            }
        }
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
            }) => {
                self.note_worker(heritage, &call.arguments, call.span.start, true);
            }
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
        if let Some(Expression::StaticMemberExpression(member)) = arguments
            .first()
            .and_then(Argument::as_expression)
            .map(Expression::get_inner_expression)
        {
            if member.property.name == "name" {
                if let Some(id) = self
                    .fields
                    .receiver(&member.object)
                    .or_else(|| self.member_field(&member.object))
                {
                    self.facts.class_fields.members.workers.push((index, id));
                }
            }
        }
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
