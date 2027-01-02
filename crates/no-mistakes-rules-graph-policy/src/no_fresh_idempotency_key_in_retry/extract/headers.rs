//! Recognize header receivers from bindings, never from method names alone.
use super::super::facts::SymId;
use super::body::ExtractCtx;
use super::callee::{static_member_name, unwrap_expr};
use oxc_ast::ast::{Expression, IdentifierReference, TSType, TSTypeAnnotation, TSTypeName};

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Receiver {
    Headers,
    Request,
    ClientRequest,
}

impl ExtractCtx<'_, '_> {
    fn global_receiver(&self, id: &IdentifierReference<'_>) -> Option<Receiver> {
        if self
            .scoping
            .get_reference(id.reference_id())
            .symbol_id()
            .is_some()
        {
            return None;
        }
        match id.name.as_str() {
            "Headers" => Some(Receiver::Headers),
            "Request" => Some(Receiver::Request),
            _ => None,
        }
    }

    pub(super) fn is_headers_constructor(&self, callee: &Expression<'_>) -> bool {
        matches!(unwrap_expr(callee), Expression::Identifier(id) if self.global_receiver(id) == Some(Receiver::Headers))
    }

    fn receiver(&self, expr: &Expression<'_>) -> Option<Receiver> {
        match unwrap_expr(expr) {
            Expression::Identifier(id) => {
                let sym = self.scoping.get_reference(id.reference_id()).symbol_id()?;
                self.receivers.get(&(sym.index() as SymId)).copied()
            }
            Expression::NewExpression(new) => {
                let Expression::Identifier(id) = unwrap_expr(&new.callee) else {
                    return None;
                };
                self.global_receiver(id)
            }
            other => {
                let member = other.as_member_expression()?;
                (static_member_name(member)? == "headers"
                    && self.receiver(member.object())? == Receiver::Request)
                    .then_some(Receiver::Headers)
            }
        }
    }

    pub(super) fn header_method(&self, expr: &Expression<'_>, method: &str) -> bool {
        matches!(
            (method, self.receiver(expr)),
            ("set" | "append", Some(Receiver::Headers))
                | ("setHeader", Some(Receiver::ClientRequest))
        )
    }

    pub(super) fn record_receiver(
        &mut self,
        symbol: SymId,
        annotation: Option<&TSTypeAnnotation<'_>>,
        init: Option<&Expression<'_>>,
    ) {
        let annotated = || {
            let TSType::TSTypeReference(reference) = &annotation?.type_annotation else {
                return None;
            };
            let TSTypeName::IdentifierReference(id) = &reference.type_name else {
                return None;
            };
            if let Some(sym) = self.scoping.get_reference(id.reference_id()).symbol_id() {
                return self
                    .facts
                    .client_requests
                    .contains(&(sym.index() as SymId))
                    .then_some(Receiver::ClientRequest);
            }
            self.global_receiver(id)
        };
        if let Some(kind) = init.and_then(|expr| self.receiver(expr)).or_else(annotated) {
            self.receivers.insert(symbol, kind);
        }
    }
}
