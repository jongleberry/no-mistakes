use super::eslint_plugin_rules::is_eslint_plugin_rule;
use super::known_rules::known_rule;
use super::scopes::FileCommentScope;
use super::selector_exclusions::SelectorExclusions;
use crate::codebase::rules::suppression::SuppressionDirective;
use crate::codebase::rules::{postgres_unanalyzable_schema as schema, test_no_duplicate_bodies};
use crate::codebase::ts_source::{project_directive, HostDirective, Misplacement};

// Statement parsers can report a migration parse failure without any
// schema consumer enabled. Generated-column predicates is in RULE_IDS.
const STATEMENT_RULES: &[&str] = &[
    "postgres-bounded-statements",
    "postgres-conflict-ordering",
    "postgres-explicit-columns",
    "postgres-indexed-predicates",
    "postgres-lock-inventory",
    "postgres-lock-reason",
    "postgres-no-duplicate-keyed-lookups",
    "postgres-no-offset",
    "postgres-no-transformed-uuid-predicates",
    "postgres-required-predicates",
    "postgres-sql-shape-policy",
];

#[doc(hidden)]
pub struct PreparedComment {
    pub(super) file: String,
    pub(super) rule: String,
    #[doc(hidden)]
    pub directive: SuppressionDirective,
    pub(super) status: DirectiveStatus,
    pub(super) consumers: Vec<&'static str>,
}

#[derive(Clone, Copy)]
pub(super) enum DirectiveStatus {
    Enabled,
    Disabled,
    Unknown,
    IneffectivePlacement(Misplacement),
}

/// What the audit says about one rule in one file. It depends only on the scope, so
/// it is known before the comments of a JavaScript file are.
#[derive(Clone)]
pub(super) struct RuleStatus {
    consumers: Vec<&'static str>,
    effective: Option<DirectiveStatus>,
    report_placement: bool,
}

impl RuleStatus {
    pub(super) fn new(
        rule: &str,
        scope: &FileCommentScope<'_>,
        exclusions: &SelectorExclusions<'_>,
        audit_hygiene: bool,
    ) -> Self {
        let silent = Self {
            consumers: Vec::new(),
            effective: None,
            report_placement: false,
        };
        let shared = rule == schema::PARSE_DIRECTIVE;
        // Preserve this file's selected consumers so an unrelated failure
        // cannot prevent the unused-directive check.
        let consumers: Vec<_> = if shared {
            schema::RULE_IDS
                .iter()
                .chain(STATEMENT_RULES)
                .copied()
                .filter(|id| scope.enabled.contains(id))
                .collect()
        } else {
            Vec::new()
        };
        let enabled = scope.enabled.contains(rule) || !consumers.is_empty();
        let omitted_integration =
            exclusions.omits_integration && rule == "integration-test-no-mocks" && !enabled;
        // A name that both tools own stays a `check` rule.
        let known = known_rule(rule);
        if omitted_integration
            || (!known && is_eslint_plugin_rule(rule))
            || exclusions.rules.contains(rule)
            || (scope.duplicate_body_only && rule != test_no_duplicate_bodies::RULE_ID)
        {
            return silent;
        }
        let selector_skipped = scope.selector_skipped.contains(rule)
            || (shared
                && schema::RULE_IDS
                    .iter()
                    .chain(STATEMENT_RULES)
                    .any(|id| scope.selector_skipped.contains(id)));
        let report_placement =
            audit_hygiene && !scope.unknown_only && (enabled || !selector_skipped);
        let effective = if selector_skipped {
            None
        } else if !known {
            Some(DirectiveStatus::Unknown)
        } else if scope.unknown_only || !audit_hygiene {
            None
        } else if enabled {
            Some(DirectiveStatus::Enabled)
        } else if scope.skipped.contains(rule) {
            None
        } else {
            Some(DirectiveStatus::Disabled)
        };
        Self {
            consumers,
            effective,
            report_placement,
        }
    }

    pub(super) fn is_silent(&self) -> bool {
        self.effective.is_none() && !self.report_placement
    }

    pub(super) fn prepare(&self, file: &str, item: &HostDirective) -> Option<PreparedComment> {
        let status = match item.misplaced {
            // ESLint reads the whole list, so a name that the plugin also has works there.
            Some(Misplacement::Listed) if is_eslint_plugin_rule(&item.rule) => return None,
            // An unknown name is a typo first. Its place in a list matters less.
            Some(Misplacement::Listed)
                if matches!(self.effective, Some(DirectiveStatus::Unknown)) =>
            {
                DirectiveStatus::Unknown
            }
            Some(reason) if self.report_placement => DirectiveStatus::IneffectivePlacement(reason),
            _ => self.effective?,
        };
        Some(PreparedComment {
            file: file.to_owned(),
            rule: item.rule.to_string(),
            directive: project_directive(item.directive),
            status,
            consumers: self.consumers.clone(),
        })
    }
}
