use super::QueueVisitor;
use crate::extract_helpers::{export_name, is_queue_package};
use crate::extract_model::ImportBinding;
use no_mistakes_ts_facts::ast::js_literal;
use oxc_ast::ast::{CallExpression, Expression, ImportDeclaration, ImportDeclarationSpecifier};
use oxc_ast_visit::Visit;

impl<'a> QueueVisitor<'a> {
    pub(super) fn note_namespace_source(&mut self, expr: &Expression<'_>) {
        if let Some(source) = crate::extract_helpers::static_string(expr.get_inner_expression()) {
            self.facts.forwarding.namespace_sources.push(source);
        }
    }

    pub(super) fn note_call(&mut self, call: &CallExpression<'a>) {
        if call.callee.is_specific_id("require") {
            if let Some(source) = call
                .arguments
                .first()
                .and_then(oxc_ast::ast::Argument::as_expression)
            {
                self.note_namespace_source(source);
            }
        }
        crate::single_flight::note(self, call);
        crate::job_options::note_call(self, call);
        self.note_wait_call(call);
        crate::extract_worker_rate_limit::note_call(self, call);
        crate::extract_job_id::note_call(self, call);
        self.note_enqueue_call(call);
        crate::extract_factory::note_factory_call(self, call);
        let wrapper_call = self.alloc(call);
        crate::enqueue_wrapper::note_call(self, wrapper_call);
        crate::extract_processor::note_log(self, call);
    }

    pub(super) fn register_import(&mut self, import: &ImportDeclaration<'a>) {
        let source = js_literal(&import.source).into_owned();
        let queue_pkg = is_queue_package(&source);
        self.facts.has_queue_package_import |= queue_pkg;
        let type_only = import.import_kind.is_type();
        let mut runtime = import.specifiers.as_ref().is_none_or(|s| s.is_empty());
        self.note_rate_limit_import(import, queue_pkg);
        for specifier in import.specifiers.iter().flatten() {
            let erased = self.facts.class_fields.record_import(specifier, type_only);
            runtime |= !erased;
            self.sender_imports
                .note(specifier, self.facts.imports.len());
            match specifier {
                ImportDeclarationSpecifier::ImportSpecifier(spec) => {
                    let imported = export_name(&spec.imported);
                    let local = spec.local.name.to_string();
                    if !erased {
                        self.note_wait_import(&spec.local, &imported, import.span.end);
                    } else if self.scoping.is_none() {
                        self.sender_imports
                            .type_only
                            .insert(spec.local.name.as_str());
                    }
                    if queue_pkg {
                        if let Some(target) = match imported.as_str() {
                            name if crate::extract_helpers::is_queue_class(&source, name) => {
                                Some(&mut self.queue_classes)
                            }
                            name if crate::extract_helpers::is_worker_class(&source, name) => {
                                Some(&mut self.worker_classes)
                            }
                            "FlowProducer" => Some(&mut self.flow_classes),
                            _ => None,
                        } {
                            target.insert(local.clone());
                        }
                    }
                    super::super::extract_factory::note_named_import(
                        self, &imported, &local, &source,
                    );
                    self.facts.imports.push(ImportBinding {
                        local,
                        imported,
                        source: source.clone(),
                    });
                }
                ImportDeclarationSpecifier::ImportDefaultSpecifier(spec) => {
                    let local = spec.local.name.as_str();
                    if let Some(role) = self.roles.worker.iter().find(|r| r.callee == local) {
                        self.worker_factories
                            .insert(local.to_owned(), (role.name, role.processor));
                    }
                    self.facts.imports.push(ImportBinding {
                        local: spec.local.name.as_str().to_string(),
                        imported: "default".to_string(),
                        source: source.clone(),
                    });
                }
                ImportDeclarationSpecifier::ImportNamespaceSpecifier(spec) => {
                    let local = spec.local.name.to_string();
                    self.facts
                        .namespace_imports
                        .insert(local.clone(), source.clone());
                    self.namespace_imports.insert(local, source.clone());
                }
            }
        }
        if queue_pkg && runtime && !type_only {
            self.facts.class_fields.members.runtime_queue_package = true;
        }
    }

    pub(super) fn namespace_queue_source(&self, expr: &Expression<'_>) -> Option<&str> {
        let Expression::StaticMemberExpression(member) = expr.get_inner_expression() else {
            return None;
        };
        let Expression::Identifier(id) = member.object.get_inner_expression() else {
            return None;
        };
        let source = self.namespace_imports.get(id.name.as_str())?;
        (is_queue_package(source)
            && crate::extract_helpers::is_queue_class(source, member.property.name.as_str()))
        .then_some(source)
    }

    pub fn is_flow_constructor(&self, expr: &Expression<'_>) -> bool {
        matches!(expr, Expression::Identifier(id) if self.flow_classes.contains(id.name.as_str()))
    }

    pub(super) fn stamp_worker(&mut self, recorded: usize) {
        let end = self.facts.producers.len();
        self.workers.own_producers(recorded..end);
    }

    /// `ns.q.add`: the root is an import, so the member call is a producer even
    /// when the queue behind that member does not resolve.
    pub(crate) fn imported_member_binding(&self, object: &Expression<'_>) -> Option<String> {
        let Expression::StaticMemberExpression(member) = object else {
            return None;
        };
        let Expression::Identifier(root) = &member.object else {
            return None;
        };
        let name = root.name.as_str();
        if !self.facts.string_imports.contains_key(name)
            && !self.namespace_imports.contains_key(name)
        {
            return None;
        }
        Some(format!("{name}.{}", member.property.name))
    }

    pub fn tracks_job_name(&self, expr: &Expression<'_>) -> bool {
        match expr {
            Expression::Identifier(id) => self.job_frames.iter().any(|frame| {
                frame
                    .name_idents
                    .iter()
                    .any(|name| name == id.name.as_str())
            }),
            Expression::StaticMemberExpression(member) => {
                member.property.name == "name" && self.tracks_job_object(&member.object)
            }
            _ => false,
        }
    }

    pub fn tracks_job_object(&self, expr: &Expression<'_>) -> bool {
        no_mistakes_ts_analysis::ts_queues::values::tracks_job_object(&self.job_frames, expr)
    }

    pub fn tracks_job_token(&self, expr: &Expression<'_>) -> bool {
        no_mistakes_ts_analysis::ts_queues::values::tracks_job_token(&self.job_frames, expr)
    }
}

impl QueueVisitor<'_> {
    pub(crate) fn enter_worker(&mut self, span: oxc_span::Span) -> bool {
        if self
            .workers
            .dead
            .iter()
            .any(|dead| dead.start <= span.start && span.end <= dead.end)
        {
            return false;
        }
        let Some(&(start, end, _)) = self
            .processor_spans
            .iter()
            .filter(|record| span.start >= record.0 && span.end <= record.1)
            .min_by_key(|record| record.1.saturating_sub(record.0))
        else {
            return false;
        };
        let owners = self
            .processor_spans
            .iter()
            .filter(|record| record.0 == start && record.1 == end)
            .map(|record| record.2)
            .collect();
        self.workers.enter(start, owners);
        true
    }
}
