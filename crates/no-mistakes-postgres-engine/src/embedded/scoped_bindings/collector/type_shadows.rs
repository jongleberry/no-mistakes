use super::ScopeCollector;
use oxc_ast::ast::TSTypeParameterDeclaration;
use oxc_span::Span;

pub(super) type Identity = super::super::super::UndeclaredExecutorType;

pub(super) struct PendingAnnotation {
    pub(super) binding: (String, u32),
    pub(super) candidates: Vec<(String, Vec<String>, Identity)>,
    pub(super) this_scope: Option<Span>,
}

impl ScopeCollector {
    pub(super) fn record_type_shadow(&mut self, name: &str) {
        self.type_shadows
            .push((name.to_string(), *self.scopes.last().expect("scope")));
    }

    pub(super) fn record_type_parameters(
        &mut self,
        parameters: Option<&TSTypeParameterDeclaration<'_>>,
        span: Span,
    ) {
        if let Some(parameters) = parameters {
            self.type_shadows.extend(
                parameters
                    .params
                    .iter()
                    .map(|parameter| (parameter.name.name.to_string(), span)),
            );
        }
    }

    pub(in crate::embedded::scoped_bindings) fn finish_transaction_parameters(&mut self) {
        for (ty, name, span) in self.transaction_parameters.drain(..) {
            if !self.type_shadows.iter().any(|(shadow, scope)| {
                *shadow == ty && scope.start <= span.start && span.start < scope.end
            }) {
                self.found.transaction_parameters.insert(span.start);
                self.found.transactions.entry(name).or_default().push(span);
            }
        }
    }

    pub(in crate::embedded::scoped_bindings) fn finish_undeclared_annotations(&mut self) {
        // Local type declarations shadow throughout their scope, including before
        // their declaration. Resolve after the same walk has seen all declarations.
        for pending in self.pending_annotations.drain(..) {
            let mut identities = super::super::UndeclaredReceiverTypes::new();
            for (path, names, mut identity) in pending.candidates {
                if names.iter().any(|name| {
                    self.type_shadows.iter().any(|(shadow, scope)| {
                        shadow == name
                            && scope.start <= pending.binding.1
                            && pending.binding.1 < scope.end
                    })
                }) {
                    continue;
                }
                identity.explicit_annotation = true;
                identity.known_type = true;
                identity.receiver_name = pending.binding.0.clone();
                identities.entry(path).or_insert(identity);
            }
            if let Some(scope) = pending.this_scope {
                if let Some((_, types)) = self
                    .found
                    .undeclared_this
                    .iter_mut()
                    .find(|(span, _)| *span == scope)
                {
                    types.extend(identities);
                }
            } else {
                self.found
                    .undeclared
                    .entry(pending.binding.1)
                    .or_default()
                    .insert(pending.binding.0, identities);
            }
        }
    }
}

impl ScopeCollector {
    // Type declarations apply throughout their statement list, including
    // parameters preceding the declaration in source order.
    pub(super) fn record_readonly_shadow(&mut self, statements: &[oxc_ast::ast::Statement<'_>]) {
        use oxc_ast::ast::{Declaration, Statement};
        if statements.iter().any(|statement| {
            let declaration = match statement {
                Statement::ImportDeclaration(import) => {
                    return import.specifiers.as_ref().is_some_and(|items| {
                        items.iter().any(|item| item.local().name == "Readonly")
                    })
                }
                Statement::ExportDeclaration(export) => Some(&export.declaration),
                _ => statement.as_declaration(),
            };
            declaration.is_some_and(|decl| {
                !matches!(decl, Declaration::FunctionDeclaration(_))
                    && decl.id().is_some_and(|id| id.name == "Readonly")
            })
        }) {
            self.record_type_shadow("Readonly");
        }
    }

    pub(super) fn shadowed_readonly(&self, ty: &oxc_ast::ast::TSType<'_>) -> bool {
        use oxc_ast::ast::TSType;
        use oxc_span::GetSpan;
        if let TSType::TSUnionType(union) = ty {
            return union.types.iter().any(|part| self.shadowed_readonly(part));
        }
        let Some(parts) = crate::executor_types::parts(ty) else {
            return false;
        };
        (matches!(ty, TSType::TSTypeReference(_))
            && self.type_shadows.iter().any(|(name, scope)| {
                name == "Readonly" && scope.start <= ty.span().start && ty.span().start < scope.end
            }))
            || parts.iter().any(|part| self.shadowed_readonly(part))
    }
}
