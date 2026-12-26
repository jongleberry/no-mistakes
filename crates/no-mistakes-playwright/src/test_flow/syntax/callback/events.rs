use super::{CallExpression, CallbackKind, CallbackParamFinder, Expression, ROUTE_METHODS};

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

    pub(super) fn record_event_method(&mut self, call: &CallExpression<'_>) {
        let Expression::StaticMemberExpression(member) = call.callee.get_inner_expression() else {
            return;
        };
        let event = match member.property.name.as_str() {
            "status" | "ok" => CallbackKind::Response,
            "method" if self.route_request(&member.object) => CallbackKind::Route,
            "method" => CallbackKind::Request,
            "accept" | "dismiss" => CallbackKind::Dialog,
            name if ROUTE_METHODS.contains(&name) => CallbackKind::Route,
            _ => return,
        };
        if self.expr_tracks_handle(&member.object) {
            self.kind = if self.kind <= CallbackKind::Awaited || self.kind == event {
                event
            } else {
                CallbackKind::ImmediateOp
            };
        }
    }
}
