use super::rule_docs_helpers::{read, repo_root, rule_ids_from_source};

#[test]
fn ast_grep_ignore_freshness_documents_tracked_inventory_controls() {
    let rule = no_mistakes::codebase::rules::AST_GREP_IGNORE_FRESHNESS;
    assert_eq!(rule, "ast-grep-ignore-freshness");
    assert!(rule_ids_from_source(&repo_root()).contains(rule));
    let body = read(&crate::docs_rule_pages::RulePages::load(&repo_root()).rule_page_path(rule));
    for phrase in [
        "files",
        "sgconfig.yml",
        "tracked",
        "untracked",
        "dotfile",
        "glob",
        "---",
        "flow",
        "directory",
    ] {
        assert!(body.contains(phrase), "missing {phrase}");
    }
}

#[test]
fn github_actions_action_input_policy_is_in_the_public_rule_inventory() {
    let rule = no_mistakes::codebase::rules::GITHUB_ACTIONS_ACTION_INPUT_POLICY;
    assert_eq!(rule, "github-actions-action-input-policy");
    assert!(rule_ids_from_source(&repo_root()).contains(rule));
    let body = read(&crate::docs_rule_pages::RulePages::load(&repo_root()).rule_page_path(rule));
    for option in ["actions:", "uses:", "require:", "ban:", "include:"] {
        assert!(body.contains(option), "missing {option}");
    }
}

#[test]
fn github_actions_env_policy_is_in_the_public_rule_inventory() {
    let rule = no_mistakes::codebase::rules::GITHUB_ACTIONS_ENV_POLICY;
    assert_eq!(rule, "github-actions-env-policy");
    assert!(rule_ids_from_source(&repo_root()).contains(rule));
    let body = read(&crate::docs_rule_pages::RulePages::load(&repo_root()).rule_page_path(rule));
    for option in ["required:", "forbidden:", "include"] {
        assert!(body.contains(option), "missing {option}");
    }
}

#[test]
fn github_actions_job_permissions_is_in_the_public_rule_inventory() {
    let rule = no_mistakes::codebase::rules::GITHUB_ACTIONS_JOB_PERMISSIONS;
    assert_eq!(rule, "github-actions-job-permissions");
    assert!(rule_ids_from_source(&repo_root()).contains(rule));
    let root = repo_root();
    let doc = read(&crate::docs_rule_pages::RulePages::load(&root).rule_page_path(rule));
    let config_doc = read(
        &root.join("plugins/no-mistakes/skills/no-mistakes/references/docs/configuration/rules.md"),
    );
    for option in ["requireWorkflowPermissions", "defaultCeiling", "ceilings"] {
        assert!(doc.contains(option), "missing {option} in rule doc");
        assert!(
            config_doc.contains(option),
            "missing {option} in config doc"
        );
    }
}

#[test]
fn github_actions_required_pr_path_filters_are_documented() {
    let rule = no_mistakes::codebase::rules::GITHUB_ACTIONS_NO_REQUIRED_PR_PATH_FILTERS;
    assert_eq!(rule, "github-actions-no-required-pr-path-filters");
    let root = repo_root();
    assert!(rule_ids_from_source(&root).contains(rule));
    assert!(root.join(format!("docs/rules/{rule}.md")).is_file());
    for path in [
        "docs/rules/README.md",
        "plugins/no-mistakes/skills/no-mistakes/references/docs/cli/check.md",
        "plugins/no-mistakes/skills/no-mistakes/references/docs/node-api.md",
        "plugins/no-mistakes/skills/no-mistakes/references/docs/configuration/rules.md",
    ] {
        assert!(read(&root.join(path)).contains(rule), "{path}");
    }
}

#[test]
fn postgres_pool_error_listener_rule_has_public_documentation() {
    let page = "postgres-pool-requires-error-listener.md";
    let docs = repo_root().join("docs/eslint-rules");
    assert!(read(&docs.join("README.md")).contains(page));
    let reference = repo_root()
        .join("plugins/no-mistakes/skills/no-mistakes/references/docs/eslint-rules")
        .join(page);
    let body = read(&reference);
    for contract in [
        "extraModules",
        "once",
        "addListener",
        "no-mistakes-disable-file",
    ] {
        assert!(body.contains(contract), "missing {contract}");
    }
}

#[test]
fn github_actions_no_insta_snapshot_updates_is_in_the_public_rule_inventory() {
    let rule = no_mistakes::codebase::rules::GITHUB_ACTIONS_NO_INSTA_SNAPSHOT_UPDATES;
    assert_eq!(rule, "github-actions-no-insta-snapshot-updates");
    let root = repo_root();
    assert!(rule_ids_from_source(&root).contains(rule));
    let body = read(&crate::docs_rule_pages::RulePages::load(&root).rule_page_path(rule));
    for phrase in ["off by default", "INSTA_UPDATE", "## Suppression"] {
        assert!(body.contains(phrase), "missing {phrase}");
    }
}

#[test]
fn swift_max_lines_per_file_is_in_the_public_rule_inventory() {
    let rule = no_mistakes::codebase::rules::SWIFT_MAX_LINES_PER_FILE;
    let root = repo_root();
    assert!(rule_ids_from_source(&root).contains(rule));
    let page = format!("{rule}.md");
    assert!(root.join("docs/rules").join(&page).is_file());
    for entry in [
        "docs/rules/README.md",
        "docs/feature-parity.md",
        "plugins/no-mistakes/skills/no-mistakes/references/docs/cli/check.md",
        "plugins/no-mistakes/skills/no-mistakes/references/docs/node-api.md",
        "plugins/no-mistakes/skills/no-mistakes/references/docs/configuration/rules.md",
    ] {
        assert!(read(&root.join(entry)).contains(&page), "{entry}");
    }
}

#[test]
fn swift_darwin_imports_are_in_the_public_rule_inventory() {
    let rule = no_mistakes::codebase::rules::SWIFT_NO_UNGUARDED_DARWIN_IMPORT;
    let root = repo_root();
    assert!(rule_ids_from_source(&root).contains(rule));
    let page = format!("{rule}.md");
    assert!(root.join("docs/rules").join(&page).is_file());
    for entry in [
        "docs/rules/README.md",
        "plugins/no-mistakes/skills/no-mistakes/references/docs/cli/check.md",
        "plugins/no-mistakes/skills/no-mistakes/references/docs/node-api.md",
        "plugins/no-mistakes/skills/no-mistakes/references/docs/configuration/rules.md",
    ] {
        assert!(read(&root.join(entry)).contains(&page), "{entry}");
    }
}

#[test]
fn terraform_iam_wildcard_rule_is_documented() {
    let rule = no_mistakes::codebase::rules::TERRAFORM_IAM_NO_UNDOCUMENTED_WILDCARDS;
    let root = repo_root();
    assert!(rule_ids_from_source(&root).contains(rule));
    assert!(root.join(format!("docs/rules/{rule}.md")).is_file());
    for path in [
        "docs/rules/README.md",
        "plugins/no-mistakes/skills/no-mistakes/references/docs/configuration/rules.md",
        "plugins/no-mistakes/skills/no-mistakes/references/docs/cli/check.md",
        "plugins/no-mistakes/skills/no-mistakes/references/docs/node-api.md",
        "docs/feature-parity.md",
        "plugins/no-mistakes/skills/no-mistakes/references/limits-and-fallbacks.md",
    ] {
        assert!(read(&root.join(path)).contains(rule), "{path}");
    }
}

#[test]
fn native_control_nesting_is_in_the_public_rule_inventory() {
    let rule = no_mistakes::codebase::rules::REACT_NO_NESTED_BUTTONS_AND_LINKS;
    let root = repo_root();
    assert!(rule_ids_from_source(&root).contains(rule));
    for path in [
        "docs/rules/README.md",
        "docs/rules/react-no-nested-buttons-and-links.md",
        "plugins/no-mistakes/skills/no-mistakes/references/docs/configuration/rules.md",
        "plugins/no-mistakes/skills/no-mistakes/references/docs/cli/check.md",
        "plugins/no-mistakes/skills/no-mistakes/references/docs/node-api.md",
        "docs/feature-parity.md",
        "plugins/no-mistakes/skills/no-mistakes/references/limits-and-fallbacks.md",
    ] {
        assert!(read(&root.join(path)).contains(rule), "{path}");
    }
}

#[test]
fn react_no_shared_pending_id_is_in_the_public_rule_inventory() {
    let rule = no_mistakes::codebase::rules::REACT_NO_SHARED_PENDING_ID;
    let root = repo_root();
    assert!(rule_ids_from_source(&root).contains(rule));
    for path in [
        "docs/rules/README.md",
        "docs/rules/react-no-shared-pending-id.md",
        "plugins/no-mistakes/skills/no-mistakes/references/docs/configuration/rules.md",
        "plugins/no-mistakes/skills/no-mistakes/references/docs/cli/check.md",
        "plugins/no-mistakes/skills/no-mistakes/references/docs/node-api.md",
        "docs/feature-parity.md",
        "plugins/no-mistakes/skills/no-mistakes/references/limits-and-fallbacks.md",
    ] {
        assert!(read(&root.join(path)).contains(rule), "{path}");
    }
}

#[test]
fn no_fresh_idempotency_key_in_retry_is_in_the_public_rule_inventory() {
    let rule = no_mistakes::codebase::rules::NO_FRESH_IDEMPOTENCY_KEY_IN_RETRY;
    let root = repo_root();
    assert!(rule_ids_from_source(&root).contains(rule));
    for path in [
        "docs/rules/README.md",
        "docs/rules/no-fresh-idempotency-key-in-retry.md",
        "plugins/no-mistakes/skills/no-mistakes/references/docs/configuration/rules.md",
        "plugins/no-mistakes/skills/no-mistakes/references/docs/cli/check.md",
        "plugins/no-mistakes/skills/no-mistakes/references/docs/node-api.md",
        "docs/feature-parity.md",
        "plugins/no-mistakes/skills/no-mistakes/references/limits-and-fallbacks.md",
    ] {
        assert!(read(&root.join(path)).contains(rule), "{path}");
    }
}

#[test]
fn package_json_export_target_prefix_is_in_the_public_rule_inventory() {
    let rule = no_mistakes::codebase::rules::PACKAGE_JSON_EXPORT_TARGET_PREFIX;
    let root = repo_root();
    assert!(rule_ids_from_source(&root).contains(rule));
    assert!(root.join(format!("docs/rules/{rule}.md")).is_file());
    for path in [
        "docs/rules/README.md",
        "plugins/no-mistakes/skills/no-mistakes/references/docs/cli/check.md",
        "plugins/no-mistakes/skills/no-mistakes/references/docs/configuration/rules.md",
        "plugins/no-mistakes/skills/no-mistakes/references/docs/node-api.md",
        "docs/feature-parity.md",
        "plugins/no-mistakes/skills/no-mistakes/references/limits-and-fallbacks.md",
    ] {
        assert!(read(&root.join(path)).contains(rule), "{path}");
    }
}

#[test]
fn github_actions_cache_setup_policy_is_in_the_public_inventory() {
    let rule = no_mistakes::codebase::rules::GITHUB_ACTIONS_CACHE_SETUP_POLICY;
    let root = repo_root();
    assert!(rule_ids_from_source(&root).contains(rule));
    assert!(root.join(format!("docs/rules/{rule}.md")).is_file());
    for file in [
        "plugins/no-mistakes/skills/no-mistakes/references/docs/configuration/rules.md",
        "plugins/no-mistakes/skills/no-mistakes/references/docs/node-api.md",
        "plugins/no-mistakes-rules/skills/github-actions-rules/SKILL.md",
    ] {
        assert!(read(&root.join(file)).contains(rule), "{file}");
    }
}

#[test]
fn postgres_lock_reason_is_in_the_public_rule_inventory() {
    let rule = no_mistakes::codebase::rules::POSTGRES_LOCK_REASON;
    assert_eq!(rule, "postgres-lock-reason");
    let root = repo_root();
    assert!(rule_ids_from_source(&root).contains(rule));
    assert!(root.join(format!("docs/rules/{rule}.md")).is_file());
    assert!(root
        .join(format!(
            "plugins/no-mistakes/skills/no-mistakes/references/rules/{rule}.md"
        ))
        .is_file());
    for entry in [
        "docs/rules/README.md",
        "plugins/no-mistakes/skills/no-mistakes/references/docs/cli/check.md",
        "plugins/no-mistakes/skills/no-mistakes/references/docs/node-api.md",
        "plugins/no-mistakes/skills/no-mistakes/references/docs/configuration/rules.md",
        "plugins/no-mistakes/skills/no-mistakes/SKILL.md",
    ] {
        assert!(read(&root.join(entry)).contains(rule), "{entry}");
    }
}

#[test]
fn queue_rate_limit_error_delay_is_in_the_public_rule_inventory() {
    let rule = no_mistakes::codebase::rules::QUEUE_RATE_LIMIT_ERROR_DELAY;
    assert_eq!(rule, "queue-rate-limit-error-delay");
    let root = repo_root();
    assert!(rule_ids_from_source(&root).contains(rule));
    let body = read(&crate::docs_rule_pages::RulePages::load(&root).rule_page_path(rule));
    for phrase in [
        "options.targets",
        "delayArgument",
        "delayProperty",
        "unanalyzable",
        "## Suppression",
    ] {
        assert!(body.contains(phrase), "missing {phrase}");
    }
    for entry in [
        "docs/rules/README.md",
        "plugins/no-mistakes/skills/no-mistakes/references/docs/cli/check.md",
        "plugins/no-mistakes/skills/no-mistakes/references/docs/node-api.md",
        "plugins/no-mistakes/skills/no-mistakes/references/docs/configuration/rules.md",
        "docs/feature-parity.md",
        "plugins/no-mistakes/skills/no-mistakes/references/limits-and-fallbacks.md",
    ] {
        assert!(read(&root.join(entry)).contains(rule), "{entry}");
    }
}

#[test]
fn transaction_enqueue_rule_is_documented_across_check_entry_points() {
    let root = repo_root();
    let rule = "queue-no-enqueue-in-transaction";
    assert!(rule_ids_from_source(&root).contains(rule));
    for path in [
        "docs/rules/README.md",
        "plugins/no-mistakes/skills/no-mistakes/references/docs/configuration/rules.md",
        "plugins/no-mistakes/skills/no-mistakes/references/docs/cli/check.md",
        "plugins/no-mistakes/skills/no-mistakes/references/docs/node-api.md",
        "docs/feature-parity.md",
        "plugins/no-mistakes/skills/no-mistakes/SKILL.md",
    ] {
        assert!(read(&root.join(path)).contains(rule), "{path}");
    }
}

#[test]
fn github_actions_reusable_workflow_permissions_is_documented() {
    let rule = no_mistakes::codebase::rules::GITHUB_ACTIONS_REUSABLE_WORKFLOW_PERMISSIONS;
    let root = repo_root();
    assert!(rule_ids_from_source(&root).contains(rule));
    let page = read(&crate::docs_rule_pages::RulePages::load(&root).rule_page_path(rule));
    for heading in ["## Counterexample", "## Valid example", "## Suppression"] {
        assert!(page.contains(heading), "{heading}");
    }
    for path in [
        "docs/rules/README.md",
        "plugins/no-mistakes/skills/no-mistakes/references/docs/cli/check.md",
        "plugins/no-mistakes/skills/no-mistakes/references/docs/node-api.md",
        "plugins/no-mistakes/skills/no-mistakes/references/docs/configuration/rules.md",
    ] {
        assert!(read(&root.join(path)).contains(rule), "{path}");
    }
}

#[test]
fn cross_module_checks_are_in_the_public_rule_inventory() {
    let root = repo_root();
    let inventory = rule_ids_from_source(&root);
    for (rule, eslint_rule) in [
        (
            "no-placeholder-never-type-reexports",
            "no-placeholder-never-type-exports",
        ),
        (
            "playwright-consistent-component-attribute",
            "playwright-consistent-attribute",
        ),
    ] {
        assert!(inventory.contains(rule), "{rule}");
        let page = format!("{rule}.md");
        assert!(root.join("docs/rules").join(&page).is_file(), "{rule}");
        for path in [
            "docs/rules/README.md",
            "plugins/no-mistakes/skills/no-mistakes/references/docs/cli/check.md",
            "plugins/no-mistakes/skills/no-mistakes/references/docs/node-api.md",
            "plugins/no-mistakes/skills/no-mistakes/references/docs/configuration/rules.md",
            "docs/feature-parity.md",
        ] {
            assert!(read(&root.join(path)).contains(&page), "{path} {rule}");
        }
        let eslint_page = root.join(format!(
            "plugins/no-mistakes/skills/no-mistakes/references/docs/eslint-rules/{eslint_rule}.md"
        ));
        assert!(read(&eslint_page).contains(&page), "{eslint_rule}");
    }
}

#[test]
fn github_actions_runner_policy_is_documented() {
    let rule = no_mistakes::codebase::rules::GITHUB_ACTIONS_RUNNER_POLICY;
    assert_eq!(rule, "github-actions-runner-policy");
    let root = repo_root();
    assert!(rule_ids_from_source(&root).contains(rule));
    let page = read(&crate::docs_rule_pages::RulePages::load(&root).rule_page_path(rule));
    for phrase in [
        "allowedLabels",
        "requiredJobs",
        "exactLabelJobs",
        "restrictedLabels",
        "disallowServices",
        "disallowedActionPrefixes",
    ] {
        assert!(page.contains(phrase), "missing {phrase}");
    }
    for (path, target) in [
        ("docs/rules/README.md", format!("{rule}.md")),
        (
            "plugins/no-mistakes/skills/no-mistakes/references/docs/cli/check.md",
            format!("../../rules/{rule}.md"),
        ),
        (
            "plugins/no-mistakes/skills/no-mistakes/references/docs/node-api.md",
            format!("../rules/{rule}.md"),
        ),
        ("docs/feature-parity.md", format!("rules/{rule}.md")),
        (
            "plugins/no-mistakes/skills/no-mistakes/references/docs/configuration/rules.md",
            format!("../../rules/{rule}.md"),
        ),
    ] {
        let doc = read(&root.join(path));
        assert!(
            doc.contains(&format!("]({target})")),
            "{path} must link to {target}"
        );
    }
    let skill =
        root.join("plugins/no-mistakes/skills/no-mistakes/references/limits-and-fallbacks.md");
    assert!(read(&skill).contains(rule));
}

#[test]
fn container_image_policy_is_documented() {
    let rule = no_mistakes::codebase::rules::CONTAINER_IMAGE_POLICY;
    assert_eq!(rule, "container-image-policy");
    let root = repo_root();
    assert!(rule_ids_from_source(&root).contains(rule));
    let body = read(&crate::docs_rule_pages::reference_path(&root, rule));
    for phrase in [
        "allowedRegistries",
        "requireDigest",
        "allowedExpressions",
        "dockerfileGlobs",
        "excludePaths",
        "no-mistakes-disable-file",
        "no-mistakes-disable-line",
        "no-mistakes-disable-next-line",
    ] {
        assert!(body.contains(phrase), "missing {phrase}");
    }
    for path in [
        "docs/rules/README.md",
        "plugins/no-mistakes/skills/no-mistakes/references/docs/cli/check.md",
        "plugins/no-mistakes/skills/no-mistakes/references/docs/node-api.md",
        "plugins/no-mistakes/skills/no-mistakes/references/docs/configuration/rules.md",
    ] {
        assert!(read(&root.join(path)).contains(rule), "{path}");
    }
}

#[test]
fn postgres_held_client_imported_calls_is_documented() {
    let rule = no_mistakes::codebase::rules::postgres_held_client::RULE_ID;
    let root = repo_root();
    assert!(rule_ids_from_source(&root).contains(rule));
    for path in [
        "docs/rules/README.md",
        "docs/rules/postgres-held-client-imported-calls.md",
        "plugins/no-mistakes/skills/no-mistakes/references/docs/cli/check.md",
        "plugins/no-mistakes/skills/no-mistakes/references/docs/node-api.md",
        "plugins/no-mistakes/skills/no-mistakes/references/docs/configuration/rules.md",
    ] {
        assert!(read(&root.join(path)).contains(rule), "{path}");
    }
}
