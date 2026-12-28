use crate::extract_visitor::QueueVisitor;
use oxc_ast::ast::{CallExpression, Expression};

#[derive(Clone, Copy)]
pub(crate) enum Logging {
    Known,
    Bare,
    UnknownReceiver,
    Ambiguous,
}

fn logger(receiver: &Expression<'_>) -> bool {
    let receiver = receiver.get_inner_expression();
    if let Expression::Identifier(id) = receiver {
        return matches!(id.name.as_str(), "console" | "log" | "logger");
    }
    if let Some((parent, _)) = child_logger(receiver) {
        return logger(parent);
    }
    matches!(
        receiver
            .get_member_expr()
            .and_then(|member| member.static_property_name())
            .and_then(|key| key.as_str()),
        Some("console" | "log" | "logger")
    )
}

pub(crate) fn child_logger<'a, 'ast>(
    receiver: &'a Expression<'ast>,
) -> Option<(&'a Expression<'ast>, &'a CallExpression<'ast>)> {
    let Expression::CallExpression(call) = receiver.get_inner_expression() else {
        return None;
    };
    let member = call.callee.get_member_expr()?;
    (member.static_property_name()?.as_str()? == "child")
        .then_some((member.object(), call.as_ref()))
}

pub(crate) fn logging(visitor: &QueueVisitor<'_>, call: &CallExpression<'_>) -> Option<Logging> {
    let callee = call.callee.get_inner_expression();
    if callee.is_specific_id("log") {
        return Some(Logging::Bare);
    }
    let member = callee.get_member_expr()?;
    let method = member.static_property_name()?.as_str()?;
    let receiver = member.object().get_inner_expression();
    if visitor.tracks_job_object(receiver)
        && matches!(
            method,
            "log"
                | "updateProgress"
                | "clearLogs"
                | "getState"
                | "isActive"
                | "isCompleted"
                | "isFailed"
                | "isDelayed"
                | "isWaiting"
                | "isWaitingChildren"
                | "extendLock"
        )
    {
        return Some(Logging::Known);
    }
    if !matches!(
        method,
        "trace"
            | "debug"
            | "info"
            | "log"
            | "warn"
            | "error"
            | "fatal"
            | "verbose"
            | "notice"
            | "warning"
            | "critical"
            | "alert"
            | "emerg"
            | "silly"
            | "http"
    ) {
        return None;
    }
    Some(if logger(receiver) {
        Logging::Known
    } else {
        Logging::UnknownReceiver
    })
}
