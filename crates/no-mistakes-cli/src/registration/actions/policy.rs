use no_mistakes_core::codebase::rules::rule_set::ActionsRule;
use no_mistakes_rule_kernel::validate_options::globs;
use no_mistakes_rules_actions::rules;

pub(super) const ACTION_TIMEOUT_PAIR: ActionsRule = ActionsRule {
    validate: |rule, _| rules::action_timeout_pair::validate_rule(rule),
    diagnostics: |host, files, defer| {
        rules::action_timeout_pair::diagnostics_with_files_and_sources(host, files, defer)
    },
};

pub(super) const CACHE_SETUP_POLICY: ActionsRule = ActionsRule {
    validate: |rule, _| {
        no_mistakes_rules_actions::cache_setup_policy::validate_options(rule.strict_rule_options()?)
    },
    diagnostics: |host, files, defer| {
        rules::cache_setup_policy::diagnostics_with_files_and_sources(host, files, defer)
    },
};

pub(super) const CHECKOUT_CREDENTIALS: ActionsRule = ActionsRule {
    validate: |rule, _| {
        rules::checkout_credentials::validate_options(&rule.strict_rule_options()?, &|name| {
            git2::Reference::is_valid_name(name)
        })
    },
    diagnostics: |host, files, defer| {
        rules::checkout_credentials::diagnostics_with_files_and_sources(host, files, defer)
    },
};

pub(super) const CONSISTENT_ACTION_PINS: ActionsRule = ActionsRule {
    validate: |rule, _| {
        let options: no_mistakes_rules_actions::consistent_action_pins::Options =
            rule.strict_rule_options()?;
        globs(
            &rule.rule,
            "excludePaths",
            &options.exclude_paths,
            |pattern| pattern,
        )
    },
    diagnostics: |host, files, defer| {
        rules::consistent_action_pins::diagnostics_with_files_and_sources(host, files, defer)
    },
};

pub(super) const DOCKER_HOST_PORTS: ActionsRule = ActionsRule {
    validate: |rule, _| {
        rule.strict_rule_options::<no_mistakes_rules_actions::docker_host_ports::Options>()
            .map(drop)
    },
    diagnostics: |host, files, defer| {
        rules::docker_host_ports::diagnostics_with_files_and_sources(host, files, defer)
    },
};

pub(super) const DOWNLOAD_INTEGRITY: ActionsRule = ActionsRule {
    validate: |rule, _| {
        no_mistakes_rules_actions::download_integrity::compile_hosts(&rule.strict_rule_options()?)
            .map(drop)
    },
    diagnostics: |host, files, defer| {
        rules::download_integrity::diagnostics_with_files_and_sources(host, files, defer)
    },
};

pub(super) const ENV_POLICY: ActionsRule = ActionsRule {
    validate: |rule, _| {
        no_mistakes_rules_actions::env_policy::compile(&rule.strict_rule_options()?).map(drop)
    },
    diagnostics: |host, files, defer| {
        rules::workflow_files::env_policy::diagnostics_with_files_and_sources(host, files, defer)
    },
};

pub(super) const JOB_PERMISSIONS: ActionsRule = ActionsRule {
    validate: |rule, _| {
        no_mistakes_rules_actions::job_permissions::validate_options(&rule.strict_rule_options()?)
    },
    diagnostics: |host, files, defer| {
        rules::job_permissions::diagnostics_with_files_and_sources(host, files, defer)
    },
};

pub(super) const LOCAL_ACTION_CHECKOUT: ActionsRule = ActionsRule {
    validate: |rule, _| {
        rule.strict_rule_options::<no_mistakes_rules_actions::local_action_checkout::Options>()
            .map(drop)
    },
    diagnostics: |host, files, defer| {
        rules::local_action_checkout::diagnostics_with_files_and_sources(host, files, defer)
    },
};

pub(super) const NO_POLL_WAIT_JOB: ActionsRule = ActionsRule {
    validate: |rule, _| {
        no_mistakes_rules_actions::no_poll_wait_job::compile(&rule.strict_rule_options()?).map(drop)
    },
    diagnostics: |host, files, defer| {
        rules::workflow_files::no_poll_wait_job::diagnostics_with_files_and_sources(
            host, files, defer,
        )
    },
};
