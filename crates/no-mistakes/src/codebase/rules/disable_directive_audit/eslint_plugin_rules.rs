/// Rules of `eslint-plugin-no-mistakes`, sorted. Their disable comments use the same
/// keywords, but ESLint applies them and judges whether they are used.
/// A test compares this list with the plugin's registry.
const ESLINT_PLUGIN_RULE_IDS: &[&str] = &[
    "async-call-disposition",
    "async-try-catch-return-await",
    "await-array-methods",
    "forbidden-member-chains",
    "gh-api-argument-safety",
    "module-mock-boundary",
    "module-mock-preserve-exports",
    "nextjs-metadata-exports-location",
    "nextjs-no-manual-script-tags",
    "nextjs-no-static-title-on-not-found-page",
    "nextjs-static-fetch-method",
    "nextjs-static-fetch-url",
    "no-argv-main-guard",
    "no-banned-import-outside-allowed-paths",
    "no-comment-phrases",
    "no-consecutive-unbatched-reads",
    "no-delete-property",
    "no-eager-promise-fanout",
    "no-fixed-string-catch-report",
    "no-global-fetch-outside-helper",
    "no-import-only-test-files",
    "no-inline-noop-promise-catch",
    "no-locale-less-date-format",
    "no-localhost-env-fallback",
    "no-object-assign-error",
    "no-object-mutation",
    "no-placeholder-never-type-exports",
    "no-sequential-independent-awaits",
    "no-top-level-await",
    "no-unbounded-drain-loop",
    "no-vitest-sequential",
    "openai-no-chat-completions",
    "pagination-no-exact-limit-has-next",
    "playwright-assert-after-navigation",
    "playwright-assertion-timeout-cap",
    "playwright-consistent-attribute",
    "playwright-defaults",
    "playwright-literals",
    "playwright-naming-convention",
    "playwright-no-absence-only-assertions",
    "playwright-no-browser-new-page",
    "playwright-no-empty",
    "playwright-no-hoisted-unique-token",
    "playwright-no-meta-chord",
    "playwright-no-raw-scroll-pagination",
    "playwright-no-swallowed-visibility",
    "playwright-no-voided-locator",
    "playwright-prefer-get-by-test-id",
    "playwright-require-exported-component-attribute",
    "playwright-require-interaction",
    "playwright-require-interactive-test-id",
    "playwright-selector-priority",
    "playwright-test-timeout-cap",
    "playwright-unique",
    "postgres-cursor-call-contract",
    "postgres-no-async-sql-builder",
    "postgres-no-correlated-sql-builder",
    "postgres-no-executor-adapter",
    "postgres-no-external-call-while-holding-client",
    "postgres-no-manual-transaction",
    "postgres-no-nonliteral-sql-registry-key",
    "postgres-no-pool-query-while-holding-client",
    "postgres-no-unbounded-query-fanout",
    "postgres-pool-requires-error-listener",
    "react-form-locks-fields-while-saving",
    "react-no-iife-in-jsx",
    "react-no-nullish-react-node",
    "react-no-stale-row-close",
    "react-no-use-promise-resolve",
    "react-result-message-needs-live-region",
    "require-options-on-imported-call",
    "require-top-level-registration",
    "restricted-api-usage",
    "restricted-factory-usage",
    "restricted-jsx",
    "restricted-member-reads",
    "server-require-nullable-fetch-wrapper",
    "test-no-async-to-throw",
    "test-no-config-mirror-assertion",
    "test-no-delayed-rejects",
    "test-no-error-message-matching",
    "test-no-fixed-temp-paths",
    "test-no-nullish-tolerant-assertion",
    "test-no-shared-state",
    "test-no-skips",
    "test-no-style-class-assertion",
    "test-no-typed-enqueue-fake",
    "test-no-unfailable-assertion",
    "test-no-wall-time-assertions",
    "ts-no-const-aliases",
    "ts-no-export-renaming",
    "ts-no-function-aliases",
    "ts-preserve-null-option-defaults",
    "vitest-mock-test-file-naming",
    "vitest-timeout-cap",
];

/// The plugin also accepts its own prefix, and a comma-separated list of names.
pub(super) fn is_eslint_plugin_rule(name: &str) -> bool {
    let name = name.split(',').next().unwrap_or(name);
    // An explicit namespace lets newer plugins own names absent from this
    // CLI. Keep diagnosing a prefixed CLI-only rule such as complexity.
    if let Some(id) = name.strip_prefix("no-mistakes/") {
        return ESLINT_PLUGIN_RULE_IDS.binary_search(&id).is_ok()
            || (!id.is_empty()
                && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
                && !super::known_rules::known_rule(id));
    }
    ESLINT_PLUGIN_RULE_IDS.binary_search(&name).is_ok()
}

#[cfg(test)]
#[path = "eslint_plugin_rules_tests.rs"]
mod tests;
