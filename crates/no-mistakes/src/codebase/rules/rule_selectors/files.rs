use super::{local, RuleSelection, SkippedRuleReason};
use crate::codebase::rules::path_filter::RulePathFilter;
use crate::config::v2::{schema::RuleDef, DisableDirectivePolicy, NoMistakesConfig};
use anyhow::{ensure, Context, Result};
use no_mistakes_invocation::RepoPath;
use std::path::Path;

type Decision = (SkippedRuleReason, String);

impl RuleSelection {
    pub(crate) fn is_partial(&self) -> bool {
        !self.files.is_empty()
    }

    /// Resolve before discovery so a typo cannot silently produce a clean check.
    pub fn with_files(
        mut self,
        root: &Path,
        files: Option<&[String]>,
        config: Option<&Path>,
        tsconfig: Option<&Path>,
    ) -> Result<Self> {
        let Some(files) = files else { return Ok(self) };
        ensure!(!files.is_empty(), "files requires at least one file");
        for file in files {
            let lexical = crate::codebase::ts_resolver::normalize_path(
                &RepoPath::resolve_native_path(root, Path::new(file)),
            );
            ensure!(
                lexical.starts_with(root),
                "file `{file}` is outside the project root {}",
                root.display()
            );
            let path = RepoPath::resolve_native_path(root, Path::new(file))
                .canonicalize()
                .with_context(|| {
                    format!(
                        "cannot check file `{file}` under {} (missing or inaccessible)",
                        root.display()
                    )
                })?;
            let relative = path.strip_prefix(root).with_context(|| {
                format!(
                    "file `{file}` is outside the project root {}",
                    root.display()
                )
            })?;
            ensure!(path.is_file(), "`{file}` must be a regular file");
            let explicit = [config, tsconfig].into_iter().flatten().any(|p| {
                RepoPath::resolve_native_path(root, p)
                    .canonicalize()
                    .is_ok_and(|p| p == path)
            });
            ensure!(
                !explicit && !is_config(relative) && !is_config(lexical.strip_prefix(root)?),
                "configuration file `{file}` requires a full check. Run check without --files"
            );
            self.files.push(path);
        }
        self.files.sort();
        self.files.dedup();
        Ok(self)
    }

    pub(super) fn configure_files(&self, config: &mut NoMistakesConfig) {
        if self.files.is_empty() {
            return;
        }
        config.partial_files.clone_from(&self.files);
        config.only_rules_selected = true;
        config.baseline_ratchet = None;
        config.report_unused_allow_entries = DisableDirectivePolicy::Ignore;
        for rule in &mut config.rules {
            rule.report_unused_allow_entries = Some(DisableDirectivePolicy::Ignore);
        }
    }

    pub(super) fn file_decision(
        &self,
        root: &Path,
        config: &NoMistakesConfig,
        rule: &RuleDef,
    ) -> Option<Decision> {
        if self.files.is_empty() {
            return None;
        }
        if !local::IDS.contains(&rule.rule.as_str()) || rule.tests != Default::default() {
            return Some(full_check());
        }
        let option = |key: &str| rule.options.get(key);
        match rule.rule.as_str() {
            // These modes can consult another file independently of the input slice.
            "github-actions-runner-policy"
                if option("requiredJobs").is_some() || option("exactLabelJobs").is_some() =>
            {
                return Some(full_check())
            }
            "markdown-structure-budget" if option("baselineFile").is_some() => {
                return Some(full_check())
            }
            "github-actions-step-timeouts" if option("allow").is_some() => {
                return Some(full_check())
            }
            "package-json-registry-only" if option("lockfile").is_some() => {
                return Some(full_check())
            }
            "shellcheck-runner" if option("skillsLockfile").is_some() => return Some(full_check()),
            "github-actions-no-required-pr-path-filters" | "shellcheck-runner" => {
                for key in ["workflows", "shellFiles"] {
                    if let Some(paths) = option(key).and_then(|v| v.as_sequence()) {
                        if paths.iter().filter_map(|v| v.as_str()).any(|p| {
                            let path = crate::config::resolve(root, Path::new(p));
                            self.files.binary_search(&path).is_err()
                        }) {
                            return Some(outside());
                        }
                    }
                }
            }
            _ => {}
        }
        // Invalid options are diagnosed by ordinary validation.
        let filter = RulePathFilter::new(root, config, rule).ok()?;
        (!self.files.iter().any(|path| filter.is_match(path))).then(outside)
    }

    pub(super) fn react_skip(&self) -> Option<Decision> {
        self.skip_decision("assert-no-fetch")
            .or_else(|| (!self.files.is_empty()).then(full_check))
    }
}

fn full_check() -> Decision {
    (
        SkippedRuleReason::RequiresFullCheck,
        "requires a full check".into(),
    )
}

fn outside() -> Decision {
    (
        SkippedRuleReason::OutsideFileSelection,
        "required inputs outside named files".into(),
    )
}

fn is_config(path: &Path) -> bool {
    let name = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or_default();
    let config_extension = path
        .extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| crate::config::CONFIG_EXTENSIONS.contains(&e));
    (config_extension
        && (path.starts_with(".no-mistakes")
            || name.starts_with(".no-mistakes.")
            || name == "tsconfig.json"
            || name.starts_with("tsconfig.")))
        || matches!(name, "package.json" | "pnpm-workspace.yaml")
}
