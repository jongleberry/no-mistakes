//! Record value flow, leaving module identity and call results to resolution.
use super::QueueVisitor;
use crate::extract_model::QueueLibrary;
use crate::publishers::{Import, Source};
use oxc_ast::ast::{AssignmentExpression, AssignmentTarget, Expression, NewExpression};
use oxc_span::GetSpan;

impl<'a> QueueVisitor<'a> {
    pub(super) fn project_import(&self, expr: &Expression<'_>) -> Option<Import> {
        if let Some(import) = self.requires.resolve(expr) {
            return Some(import);
        }
        if let Expression::Identifier(id) = expr.get_inner_expression() {
            let i = self
                .facts
                .imports
                .iter()
                .find(|i| i.local == id.name.as_str())?;
            if self.lexical_binding(&id.name, id.span.start).is_some() {
                return None;
            }
            return Some((i.source.clone(), i.imported.clone()));
        }
        self.namespace_member(expr)
            .map(|(_, source, name)| (source, name))
    }

    pub(crate) fn publisher_sources(&self, expr: &Expression<'_>, out: &mut Vec<Source>) {
        match expr.get_inner_expression() {
            Expression::NewExpression(new) => {
                if self.is_broadcast_constructor(&new.callee, "Broadcast") {
                    out.push(Source::Broadcast);
                } else if let Some(i) = self.project_import(&new.callee) {
                    out.push(Source::Constructor(i));
                }
            }
            Expression::Identifier(id) => {
                if let Some(b) = self.lexical_binding(&id.name, id.span.start) {
                    out.push(Source::Binding(b.resolve_at));
                } else if let Some(i) = self.project_import(expr) {
                    out.push(Source::Imported(i, false));
                }
            }
            Expression::AwaitExpression(a) => self.publisher_sources(&a.argument, out),
            Expression::AssignmentExpression(a) => self.publisher_sources(&a.right, out),
            Expression::LogicalExpression(l) => {
                self.publisher_sources(&l.left, out);
                self.publisher_sources(&l.right, out);
            }
            Expression::ConditionalExpression(c) => {
                self.publisher_sources(&c.consequent, out);
                self.publisher_sources(&c.alternate, out);
            }
            Expression::CallExpression(call) => {
                if let Some(i) = self.project_import(&call.callee) {
                    out.push(Source::Imported(i, true));
                } else if let Expression::Identifier(id) = call.callee.get_inner_expression() {
                    if self.scoping.is_some_and(|scope| {
                        scope.get_root_binding(id.name).is_some_and(|s| {
                            Some(s) == crate::extract_job_id::referenced_symbol(self, id)
                        })
                    }) {
                        out.push(Source::Factory(id.name.to_string()));
                    } else {
                        out.push(Source::Unknown);
                    }
                } else {
                    out.push(Source::Unknown);
                }
            }
            _ => {}
        }
    }

    pub(super) fn publisher_value(&mut self, at: u32, expr: &Expression<'_>) {
        if !self.track_publishers {
            return;
        }
        let mut sources = Vec::new();
        self.publisher_sources(expr, &mut sources);
        if !sources.is_empty() {
            self.facts
                .publishers
                .values
                .entry(at)
                .or_default()
                .extend(sources);
        }
    }

    pub(super) fn bind_publisher_types(&mut self) {
        if !self.track_publishers {
            return;
        }
        for (at, imports) in std::mem::take(&mut self.fields.imported_types) {
            self.facts
                .publishers
                .values
                .entry(at)
                .or_default()
                .extend(imports.into_iter().map(Source::Constructor));
        }
    }

    pub(super) fn publisher_assignment(&mut self, expr: &AssignmentExpression<'_>) {
        let AssignmentTarget::AssignmentTargetIdentifier(id) = &expr.left else {
            return;
        };
        if let Some(b) = self.lexical_binding(&id.name, id.span.start) {
            self.publisher_value(b.resolve_at, &expr.right);
        }
    }

    pub(super) fn pending_stream(&mut self, name: &str, at: u32, new: &NewExpression<'_>) {
        let Some(import) = self.project_import(&new.callee) else {
            return;
        };
        let stream = new
            .arguments
            .first()
            .and_then(|arg| self.resolve_queue_name_arg(arg).0);
        // An inline export has a synthetic binding at the constructor itself.
        let module = new.span.start == at && !name.is_empty()
            || self
                .lexical_binding(name, new.span.start)
                .is_some_and(|b| b.scope_depth == 0 && b.resolve_at == at);
        self.facts
            .publishers
            .streams
            .push(crate::publishers::Stream {
                id: at,
                binding: module.then(|| name.to_owned()),
                import,
                name: stream,
            });
    }

    pub(super) fn pending_subscriber(
        &mut self,
        callee: &Expression<'a>,
        arguments: &[oxc_ast::ast::Argument<'a>],
        start: u32,
        class: bool,
    ) {
        let Some(processor) = arguments.get(1) else {
            return;
        };
        if matches!(
            processor
                .as_expression()
                .map(Expression::get_inner_expression),
            Some(
                Expression::ObjectExpression(_)
                    | Expression::ArrayExpression(_)
                    | Expression::NumericLiteral(_)
            )
        ) {
            return;
        }
        let Some(import) = self.project_import(callee) else {
            return;
        };
        let name = self.resolve_queue_name_arg(&arguments[0]);
        let span = processor.span();
        self.processor_spans.push((span.start, span.end, start));
        self.workers.pending.insert(start);
        let before = self.facts.unresolved_processor_paths.len();
        let (specifier, local) = self.processor_module(processor, start);
        self.facts.unresolved_processor_paths.truncate(before);
        let mut worker = self.worker_site(
            start,
            name,
            specifier,
            local,
            class,
            Some(QueueLibrary::GlideMq),
        );
        let filter = self.broadcast_subject_filter(arguments);
        worker.broadcast = true;
        worker.subjects = filter.subjects;
        worker.subject_imports = filter.imports;
        worker.subjects_unreadable = filter.unreadable;
        let factory = self.worker_factory(arguments);
        self.facts
            .publishers
            .workers
            .push(crate::publishers::PendingWorker {
                start,
                local_all_jobs: false,
                imported: None,
                import,
                worker,
                factory,
            });
    }
}
