use super::{CallExpression, CallbackKind, CallbackParamFinder, Expression, ROUTE_METHODS};

impl CallbackKind {
    pub(in crate::test_flow) fn accepts_event(self, event: Self) -> bool {
        self == event
            || (self == Self::RequestSource && matches!(event, Self::Response | Self::Route))
    }
}

impl CallbackParamFinder<'_, '_> {
    pub(super) fn track_request(
        &mut self,
        expr: &Expression<'_>,
        symbols: &[oxc_semantic::SymbolId],
    ) {
        if self.route_request(expr) {
            self.route_requests.extend(
                symbols
                    .iter()
                    .copied()
                    .filter(|&id| !self.semantic.scoping().symbol_is_mutated(id)),
            );
        }
    }

    fn route_request(&self, expr: &Expression<'_>) -> bool {
        match expr.get_inner_expression() {
            Expression::Identifier(id) => self.ident_in(id, &self.route_requests),
            Expression::CallExpression(call) => matches!(call.callee.get_inner_expression(),
                Expression::StaticMemberExpression(member)
                    if member.property.name == "request" && self.expr_tracks_handle(&member.object)),
            _ => false,
        }
    }

    // Route and Response both expose request(). Only share that proof for a
    // direct read on the original, immutable event parameter.
    fn event_request(&self, call: &CallExpression<'_>) -> bool {
        let Expression::StaticMemberExpression(member) = call.callee.get_inner_expression() else {
            return false;
        };
        let Expression::Identifier(id) = member.object.get_inner_expression() else {
            return false;
        };
        member.property.name == "request"
            && call.arguments.is_empty()
            && id
                .reference_id
                .get()
                .and_then(|r| self.semantic.scoping().get_reference(r).symbol_id())
                .is_some_and(|symbol| Some(symbol) == self.event_param)
    }

    pub(super) fn record_event_method(&mut self, call: &CallExpression<'_>) {
        let Expression::StaticMemberExpression(member) = call.callee.get_inner_expression() else {
            return;
        };
        let event = match member.property.name.as_str() {
            "status" | "ok" => CallbackKind::Response,
            "request" if self.event_request(call) => CallbackKind::RequestSource,
            "method" if matches!(member.object.get_inner_expression(), Expression::CallExpression(inner) if self.event_request(inner)) => {
                CallbackKind::RequestSource
            }
            "method" if self.route_request(&member.object) => CallbackKind::Route,
            "method" => CallbackKind::Request,
            "accept" | "dismiss" => CallbackKind::Dialog,
            name if ROUTE_METHODS.contains(&name) => CallbackKind::Route,
            _ => return,
        };
        if self.expr_tracks_handle(&member.object) {
            self.kind = if self.kind <= CallbackKind::Awaited || self.kind.accepts_event(event) {
                event
            } else if event.accepts_event(self.kind) {
                self.kind
            } else {
                CallbackKind::ImmediateOp
            };
        }
    }
}

// An alias, property write or escape could replace request() before the read.
pub(super) fn stable_receiver(
    semantic: &oxc_semantic::Semantic<'_>,
    id: oxc_semantic::SymbolId,
) -> bool {
    use oxc_ast::AstKind;
    let nodes = semantic.nodes();
    semantic.symbol_references(id).all(|reference| {
        let AstKind::StaticMemberExpression(member) = nodes.parent_kind(reference.node_id()) else {
            return false;
        };
        let AstKind::CallExpression(call) = nodes.parent_kind(member.node_id()) else {
            return false;
        };
        if call.optional || member.optional || !call.arguments.is_empty() {
            return false;
        }
        match member.property.name.as_str() {
            "url" | "ok" | "status" => true,
            "request" => matches!(nodes.parent_kind(call.node_id()),
                AstKind::StaticMemberExpression(method) if !method.optional && method.property.name == "method"
                && matches!(nodes.parent_kind(method.node_id()), AstKind::CallExpression(read) if !read.optional && read.arguments.is_empty())),
            _ => false,
        }
    })
}
