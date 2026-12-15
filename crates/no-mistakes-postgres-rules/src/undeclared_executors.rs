//! Missing receiver declarations are abstentions, never proof of execution.
use no_mistakes_postgres_engine::{
    EmbeddedSqlOptions, SqlObligationVerdict, SqlVerdictStatus, UndeclaredExecutorType,
};
use no_mistakes_rule_kernel::finding::RuleFinding;

pub struct Diagnostic<'a> {
    call: &'a UndeclaredExecutorType,
    subcheck: &'static str,
    message: String,
}

pub fn evaluate(call: &UndeclaredExecutorType) -> Diagnostic<'_> {
    let subcheck = if call.configured_type {
        "unresolved-configured-executor-receiver"
    } else {
        "undeclared-executor-type"
    };
    let message = if !call.known_type {
        unknown_receiver_message(&call.receiver_name, call.configured_type)
    } else if call.configured_type {
        format!(
            "configured executor receiver of type `{}` from `{}` cannot be resolved; use an explicitly typed parameter/helper (supported shape) so its SQL is checked",
            call.type_name, call.module,
        )
    } else {
        format!(
            "undeclared executor type `{}` from `{}`; add `{}` to executorTypeNames and use an explicitly typed parameter/helper so its SQL is checked",
            call.type_name, call.module, call.type_name,
        )
    };
    Diagnostic {
        call,
        subcheck,
        message,
    }
}

impl Diagnostic<'_> {
    pub fn verdict(
        &self,
        rule_id: &str,
        rel: &str,
        profile: &EmbeddedSqlOptions,
        advisory: bool,
    ) -> SqlObligationVerdict {
        SqlObligationVerdict {
            profile: profile.clone(),
            rule: rule_id.to_string(),
            application: None,
            subcheck: self.subcheck.into(),
            file: rel.into(),
            span: self.call.span,
            status: SqlVerdictStatus::Abstain,
            advisory,
            evidence: None,
            known_prefix: None,
            helper_lines: Vec::new(),
            residual_reasons: vec![self.message.clone()],
        }
    }

    pub fn finding(self, rule_id: &str, rel: &str) -> RuleFinding {
        let Self {
            call,
            subcheck,
            message,
        } = self;
        RuleFinding {
            causes: Vec::new(),
            uncovered_lines: Vec::new(),
            rule: rule_id.into(),
            file: rel.into(),
            line: call.line as usize,
            message: format!("{rel}:{}: {message}", call.line),
            import: Some(call.module.clone()),
            target: Some(subcheck.into()),
        }
    }
}

fn unknown_receiver_message(receiver_name: &str, configured_value_name: bool) -> String {
    let message = format!(
        "receiver `{receiver_name}` has no declared executor type available to this check; pass it to a helper with a parameter explicitly typed using its actual configured executor type, and add that type to executorTypeNames so the helper's SQL can be checked"
    );
    if configured_value_name {
        format!("{message} (listing the value's name `{receiver_name}` alone is not enough)")
    } else {
        message
    }
}

#[cfg(test)]
mod tests;
