//! Findings about a whole file, which report line 1 because they have no line of their own.

/// `target` names what each finding is about. Versions up to 0.117.0 left it out of some findings.
const NEWLY_NAMED: &[&str] = &[
    "agents-md-max-size",
    "doc-consistency",
    "package-json-registry-only",
    "package-json-workspace-coverage",
    "require-files-in-subdirs",
    "required-doc-section",
    "required-local-docs",
    "tsconfig-gate-coverage",
];

const OTHERS: &[&str] = &[
    "banned-paths",
    "banned-renamed-files",
    "config-path-references",
    "csharp-max-lines-per-file",
    "file-extension-policy",
    "lockfile-allowlist",
    "markdown-eval-tests",
    "markdown-reachability",
    "markdown-structure-budget",
    "nextjs-no-api-routes",
    "package-json-nested-workspace-coverage",
    "package-json-required-fields",
    "pnpm-release-age-policy",
    "require-test-per-subdir",
    "required-companion-imports",
    "rust-max-lines-per-file",
    "shellcheck-runner",
    "strict-package-layout",
    "structured-config-policy",
    "swift-max-lines-per-file",
    "test-correspondence",
    "tsconfig-file-coverage",
    "vitest-ci-path-coverage",
    "vitest-test-correspondence",
];

/// Whether the text of the reported line says nothing about the finding.
pub(super) fn applies(rule: &str, line: Option<usize>, target: Option<&str>) -> bool {
    // A `bannedPatterns` match has a real line and no target.
    let has_own_line = rule == "doc-consistency" && target.is_none();
    line == Some(1) && !has_own_line && (OTHERS.contains(&rule) || newly_named(rule, target))
}

/// Whether earlier versions may have stored this finding without its target.
pub(super) fn newly_named(rule: &str, target: Option<&str>) -> bool {
    NEWLY_NAMED.contains(&rule) && target != Some("unanalyzable")
}

#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
mod tests;
