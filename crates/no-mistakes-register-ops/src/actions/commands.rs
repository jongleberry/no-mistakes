use no_mistakes_core::codebase::rules::rule_set::ActionsRule;
use no_mistakes_rule_kernel::validate_options::globs;
use no_mistakes_rules_actions::rules;

pub(super) const PINNED_HASH: ActionsRule = ActionsRule {
    validate: |rule, _| {
        let options: no_mistakes_rules_actions::pinned_hash::Options =
            rule.strict_rule_options()?;
        globs(
            &rule.rule,
            "excludePaths",
            &options.exclude_paths,
            |pattern| pattern,
        )
    },
    diagnostics: |host, files, defer| {
        rules::pinned_hash::diagnostics_with_files_and_sources(host, files, defer)
    },
};

pub(super) const PR_DIFF_RANGE: ActionsRule = ActionsRule {
    validate: |rule, _| {
        no_mistakes_rules_actions::pr_diff_range::options::validate_options(
            &rule.strict_rule_options()?,
        )
    },
    diagnostics: |host, files, defer| {
        rules::workflow_files::pr_diff_range::diagnostics_with_files_and_sources(host, files, defer)
    },
};

pub(super) const REUSABLE_WORKFLOW_PERMISSIONS: ActionsRule = ActionsRule {
    validate: |rule, _| {
        rule.strict_rule_options::<no_mistakes_rules_actions::reusable_workflow_permissions::Options>().map(drop)
    },
    diagnostics: |host, files, defer| {
        rules::reusable_workflow_permissions::diagnostics_with_files_and_sources(host, files, defer)
    },
};

pub(super) const RUN_COMMAND_POLICY: ActionsRule = ActionsRule {
    validate: |rule, _| {
        no_mistakes_rules_actions::run_command_policy::options::compile(rule.strict_rule_options()?)
            .map(drop)
    },
    diagnostics: |host, files, defer| {
        rules::run_command_policy::diagnostics_with_files_and_sources(host, files, defer)
    },
};

pub(super) const SCRIPT_EXPRESSIONS: ActionsRule = ActionsRule {
    validate: |rule, _| {
        no_mistakes_rules_actions::script_expressions::compile_patterns(
            &rule.strict_rule_options()?,
        )
        .map(drop)
    },
    diagnostics: |host, files, defer| {
        rules::script_expressions::diagnostics_with_files_and_sources(host, files, defer)
    },
};

pub(super) const SECRET_ALLOWLIST: ActionsRule = ActionsRule {
    validate: |rule, _| {
        no_mistakes_rules_actions::secret_allowlist::validate_options(&rule.strict_rule_options()?)
    },
    diagnostics: |host, files, defer| {
        rules::secret_allowlist::diagnostics_with_files_and_sources(host, files, defer)
    },
};

pub(super) const STEP_TIMEOUTS: ActionsRule = ActionsRule {
    validate: |rule, _| {
        rules::step_timeouts::validation::validate_minutes(&rule.strict_rule_options()?)
    },
    diagnostics: |host, files, defer| {
        rules::step_timeouts::diagnostics_with_files_and_sources(host, files, defer)
    },
};

pub(super) const VITEST_PROJECT_SELECTION: ActionsRule = ActionsRule {
    validate: |rule, _| {
        no_mistakes_rules_actions::vitest_project_selection::options::compile(
            &rule.strict_rule_options()?,
        )
        .map(drop)
    },
    diagnostics: |host, files, defer| {
        rules::vitest_project_selection::diagnostics_with_files_and_sources(host, files, defer)
    },
};
