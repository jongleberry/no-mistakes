use super::{CallExpression, CallbackKind, CallbackParamFinder, Expression, ROUTE_METHODS};

impl CallbackParamFinder<'_, '_> {
    pub(super) fn record_event_method(&mut self, call: &CallExpression<'_>) {
        let Expression::StaticMemberExpression(member) = call.callee.get_inner_expression() else {
            return;
        };
        let event = match member.property.name.as_str() {
            "status" | "ok" => CallbackKind::Response,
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
