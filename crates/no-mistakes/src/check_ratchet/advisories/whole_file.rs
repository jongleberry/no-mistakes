//! Findings about a whole file, which report line 1 because they have no line of their own.

/// `target` names what each finding is about. Versions up to 0.117.0 left it out of some findings.
#[doc(hidden)]
pub const NEWLY_NAMED: &[&str] = &[
    "agents-md-max-size",
    "banned-renamed-files",
    "doc-consistency",
    "file-extension-policy",
    "markdown-reachability",
    "markdown-structure-budget",
    "package-json-registry-only",
    "package-json-workspace-coverage",
    "require-files-in-subdirs",
    "require-test-per-subdir",
    "required-doc-section",
    "required-local-docs",
    "tsconfig-gate-coverage",
];

/// As `NEWLY_NAMED`, for rules that find a real line which several findings can share.
#[doc(hidden)]
pub const NEWLY_NAMED_ON_ANY_LINE: &[&str] = &[
    "forbidden-workspace-closure",
    "package-json-nested-workspace-coverage",
    "workflow-topology-policy",
];

#[doc(hidden)]
pub const OTHERS: &[&str] = &[
    "banned-paths",
    "config-path-references",
    "csharp-max-lines-per-file",
    "dependency-license-policy",
    "forbidden-dependencies",
    "lint-rule-enforcement",
    "lockfile-allowlist",
    "markdown-eval-tests",
    "nextjs-no-api-routes",
    "package-json-required-fields",
    "playwright-coverage",
    "pnpm-release-age-policy",
    "required-companion-imports",
    "required-entrypoint-reachability",
    "rust-max-lines-per-file",
    "shellcheck-runner",
    "strict-package-layout",
    "structured-config-policy",
    "swift-max-lines-per-file",
    "test-correspondence",
    "tsconfig-file-coverage",
    "vitest-ci-path-coverage",
    "vitest-project-mapping",
    "vitest-test-correspondence",
    "workspace-package-cycles",
];

/// Reports the first line that is not a comment, so the line can be any.
const FIRST_CONTENT_LINE: &str = "markdown-child-links";

/// Whether the text of the reported line says nothing about the finding.
#[doc(hidden)]
pub fn applies(rule: &str, line: Option<usize>, target: Option<&str>) -> bool {
    // A `bannedPatterns` match has a real line and no target.
    let has_own_line = rule == "doc-consistency" && target.is_none();
    if rule == FIRST_CONTENT_LINE {
        return line.is_some();
    }
    line == Some(1)
        && !has_own_line
        && [OTHERS, NEWLY_NAMED, NEWLY_NAMED_ON_ANY_LINE]
            .iter()
            .any(|rules| rules.contains(&rule))
}

/// Whether earlier versions may have stored this finding without its target.
pub(super) fn newly_named(rule: &str, line: Option<usize>, target: Option<&str>) -> bool {
    // Package and catalog names always were targets. They have no space, the new ones do.
    let always_named =
        rule == "forbidden-workspace-closure" && target.is_some_and(|target| !target.contains(' '));
    target != Some("unanalyzable")
        && !always_named
        && (NEWLY_NAMED_ON_ANY_LINE.contains(&rule)
            || (line == Some(1) && NEWLY_NAMED.contains(&rule)))
}

#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
mod tests;
