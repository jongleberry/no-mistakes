use super::CheckFactMap;
use crate::codebase::postgres::SqlResidualReason;
use crate::codebase::rules::RuleFinding;

use crate::config::v2::{schema::RuleDef, NoMistakesConfig, Unanalyzable};

/// Direct rules can return identical messages for different applications.
/// Retain their channel and configured prefix when the row alone is ambiguous.
#[derive(Clone, Default)]
pub struct QueryApplication {
    pub(crate) label: String,
    routing: Option<(bool, String)>,
    index: Option<usize>,
    pub(crate) prefix: Option<String>,
}

impl QueryApplication {
    pub fn scanned(facts: &dyn super::SqlFactContext) -> Self {
        Self {
            index: facts.application_index(),
            ..Self::default()
        }
    }

    pub fn direct(
        config: &NoMistakesConfig,
        rule: &RuleDef,
        index: usize,
        policy: Unanalyzable,
    ) -> Self {
        let multiple = config.rule_applications(&rule.rule).len() > 1;
        let routing = multiple.then(|| {
            let blocking = matches!(policy, Unanalyzable::Report | Unanalyzable::Error)
                && !config.rule_is_advisory(&rule.rule);
            (blocking, rule.with_message(String::new()))
        });
        Self {
            label: Self::label(index, rule.name.as_deref(), multiple),
            routing,
            ..Self::default()
        }
    }

    pub(crate) fn verdict(label: String, prefix: Option<String>) -> Self {
        Self {
            label,
            prefix,
            ..Self::default()
        }
    }

    pub(crate) fn label(index: usize, name: Option<&str>, multiple: bool) -> String {
        match (multiple, name) {
            (true, Some(name)) => format!("application {name:?} (#{}): ", index + 1),
            (true, None) => format!("application #{}: ", index + 1),
            (false, Some(name)) => format!("application {name:?}: "),
            (false, None) => String::new(),
        }
    }

    pub(crate) fn matches(&self, blocking: bool, prefix: &str) -> bool {
        self.routing
            .as_ref()
            .is_none_or(|(channel, message)| *channel == blocking && message == prefix)
    }
}

/// A rule can collapse identical diagnostics on one line. Keep the call spans
/// before that happens, separately from the public per-rule rows.
pub(crate) struct QueryGap {
    pub finding: RuleFinding,
    pub span: (u32, u32),
    pub reason: SqlResidualReason,
    pub application: QueryApplication,
    pub context: [String; 3],
}

impl CheckFactMap {
    #[doc(hidden)]
    pub fn record_query_gap(
        &self,
        finding: &RuleFinding,
        span: (u32, u32),
        reason: SqlResidualReason,
        application: &QueryApplication,
        context: String,
    ) {
        self.record_query_context(
            finding,
            span,
            reason,
            application,
            [context, String::new(), String::new()],
        );
    }

    /// Group the blocker independently from the SQL prefix and test input.
    /// Some rules report a subset while others share the call site.
    pub(crate) fn record_query_context(
        &self,
        finding: &RuleFinding,
        span: (u32, u32),
        reason: SqlResidualReason,
        application: &QueryApplication,
        context: [String; 3],
    ) {
        if span.0 >= span.1 {
            return;
        }
        self.query_gaps.lock().unwrap().push(QueryGap {
            finding: finding.clone(),
            span,
            reason,
            application: application.clone(),
            context,
        });
    }

    pub(crate) fn take_query_gaps(&self, config: &NoMistakesConfig) -> Vec<QueryGap> {
        let mut gaps = std::mem::take(&mut *self.query_gaps.lock().unwrap());
        let mut applications = std::collections::BTreeMap::new();
        for gap in &mut gaps {
            let Some(index) = gap.application.index else {
                continue;
            };
            let id = &gap.finding.rule;
            let rules = applications
                .entry(id.clone())
                .or_insert_with(|| config.rule_applications(id));
            let Some(rule) = rules.get(index) else {
                continue;
            };
            gap.application.label =
                QueryApplication::label(index, rule.name.as_deref(), rules.len() > 1);
            if rules.len() > 1 {
                let prefix = rule.with_message(String::new());
                // Self-prefixed findings remain separate. Other rules share one
                // file-level message, so render only the originating prefix.
                if crate::codebase::rules::entry_messages::applies_entry_message_itself(id) {
                    gap.application.routing = Some((!config.rule_is_advisory(id), prefix));
                } else {
                    gap.application.prefix = Some(prefix);
                }
            }
        }
        gaps
    }
}
