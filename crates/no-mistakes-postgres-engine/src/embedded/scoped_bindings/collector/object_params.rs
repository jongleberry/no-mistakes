use super::{owners, NameHit, PendingRelativeSpan, ScopeCollector};
use crate::executor_types::opaque_intersection;
use oxc_ast::ast::{BindingPattern, ObjectPattern, TSSignature, TSType, TSTypeName};
use oxc_span::{GetSpan, Span};

impl ScopeCollector {
    /// Every binding is counted, so a name bound twice never derives a type.
    pub(super) fn count_binding(&mut self, id: &oxc_ast::ast::BindingIdentifier<'_>) {
        if self.typed {
            self.found.parameters.derived.bind(id.name.as_str());
        }
    }

    /// A `const` initialised from a method call takes its type from that call.
    pub(super) fn record_initialiser(
        &mut self,
        kind: oxc_ast::ast::VariableDeclarationKind,
        declarator: &oxc_ast::ast::VariableDeclarator<'_>,
        ident: &oxc_ast::ast::BindingIdentifier<'_>,
        init: &oxc_ast::ast::Expression<'_>,
    ) {
        let constant = matches!(
            kind,
            oxc_ast::ast::VariableDeclarationKind::Const
                | oxc_ast::ast::VariableDeclarationKind::AwaitUsing
                | oxc_ast::ast::VariableDeclarationKind::Using
        );
        if self.typed && constant && declarator.type_annotation.is_none() {
            let derived = &mut self.found.parameters.derived;
            derived.initialiser(ident.span.start, ident.name.as_str(), init);
        }
    }

    pub(super) fn record(&mut self, name: &str, span: Span, hit: NameHit) {
        if hit.confirmed {
            self.found.add(name, span);
        } else if !hit.owners.is_empty() {
            self.spans.push(PendingRelativeSpan {
                owners: hit.owners,
                name: name.to_string(),
                start: span.start,
                end: span.end,
            });
        }
    }

    pub(super) fn bind_params(&mut self, params: &oxc_ast::ast::FormalParameters<'_>, scope: Span) {
        for param in &params.items {
            let Some(annotation) = &param.type_annotation else {
                continue;
            };
            let annotated = &annotation.type_annotation;
            let opaque = opaque_intersection(annotated);
            match &param.pattern {
                BindingPattern::BindingIdentifier(ident) => {
                    if self.typed {
                        self.found.parameters.named_parameter(
                            ident.name.as_str(),
                            ident.span.start,
                            annotated,
                        );
                    }
                    self.record_undeclared(
                        ident.name.as_str(),
                        param.pattern.span().start,
                        annotated,
                    );
                    let span = Span::new(ident.span.start, scope.end);
                    let hit = owners::type_hit(&self.types, &self.provisional_types, annotated);
                    if opaque {
                        self.record_opaque(ident.span.start, hit);
                        continue;
                    }
                    if !self.transaction_types.is_empty()
                        && !param.optional
                        && param.initializer.is_none()
                    {
                        self.transaction_annotation(annotated, ident.name.as_str(), span);
                    }
                    self.record(ident.name.as_str(), span, hit);
                }
                BindingPattern::ObjectPattern(object) => {
                    self.bind_object_properties(
                        object,
                        annotated,
                        opaque,
                        Span::new(param.pattern.span().start, scope.end),
                    );
                }
                _ => {}
            }
        }
    }

    fn record_opaque(&mut self, start: u32, hit: NameHit) {
        if hit.confirmed || !hit.owners.is_empty() {
            self.found.opaque_parameters.insert(start);
        }
    }

    fn transaction_annotation(&mut self, ty: &TSType<'_>, name: &str, span: Span) {
        if let Some(parts) = crate::executor_types::parts(ty) {
            for part in parts {
                self.transaction_annotation(part, name, span);
            }
        } else if let TSType::TSTypeReference(reference) = ty {
            if let TSTypeName::IdentifierReference(id) = &reference.type_name {
                if self.transaction_types.contains(id.name.as_str()) {
                    self.transaction_parameters
                        .push((id.name.to_string(), name.to_string(), span));
                }
            }
        }
    }

    pub(super) fn bind_object_properties(
        &mut self,
        object: &ObjectPattern<'_>,
        annotated: &TSType<'_>,
        opaque: bool,
        scope: Span,
    ) {
        if let Some(parts) = crate::executor_types::parts(annotated) {
            for part in parts {
                self.bind_object_properties(object, part, opaque, scope);
            }
            return;
        }
        let TSType::TSTypeLiteral(literal) = annotated else {
            return;
        };
        for property in &object.properties {
            let (Some(key), BindingPattern::BindingIdentifier(local)) = (
                no_mistakes_ts_facts::ast::property_key_name(&property.key),
                &property.value,
            ) else {
                continue;
            };
            let mut uncertain = opaque;
            let mut hit = NameHit {
                confirmed: false,
                owners: Vec::new(),
            };
            let typed = literal.members.iter().any(|member| {
                let TSSignature::TSPropertySignature(signature) = member else {
                    return false;
                };
                if no_mistakes_ts_facts::ast::property_key_name(&signature.key).as_deref()
                    != Some(key.as_ref())
                {
                    return false;
                }
                let Some(annotation) = &signature.type_annotation else {
                    return false;
                };
                self.record_undeclared(
                    local.name.as_str(),
                    scope.start,
                    &annotation.type_annotation,
                );
                uncertain |= opaque_intersection(&annotation.type_annotation);
                hit = owners::type_hit(
                    &self.types,
                    &self.provisional_types,
                    &annotation.type_annotation,
                );
                hit.confirmed || !hit.owners.is_empty()
            });
            if uncertain {
                self.record_opaque(local.span.start, hit);
            } else if typed {
                self.record(local.name.as_str(), scope, hit);
            }
        }
    }
}
