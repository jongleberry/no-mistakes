mod prepare_low;
mod source_warnings;
mod support;
use crate::config::v2::{
    schema::RuleDef, AnalysisFallback, Effort, NoMistakesConfig, Unanalyzable,
};
use anyhow::Result;
pub use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
pub(crate) use prepare_low::prepare_requested_rule_config;
pub(crate) use source_warnings::source_warnings;
use std::path::{Path, PathBuf};
pub use support::RuleEffortSupport;
use support::SUPPORT;

/// Sort findings and merge repeated ones. A prepared-SQL rule keeps its
/// repeats: two places in one inserted text read alike, and the rule has
/// already merged the readings of one place.
pub fn dedup_findings(findings: &mut Vec<super::RuleFinding>) {
    findings.sort();
    findings.dedup_by(|left, right| {
        left == right
            && !crate::codebase::postgres::PREPARED_EMBEDDED_SQL_RULE_IDS
                .contains(&left.rule.as_str())
    });
}

/// The configured policy, or advisories for a rule that does not fail by default.
pub(crate) fn unanalyzable_or_advise(
    config: &NoMistakesConfig,
    rule: &RuleDef,
) -> Result<Unanalyzable> {
    let resolved = config.effective_rule_analysis(rule)?.unanalyzable;
    if rule.options.get("unanalyzable").is_some() || config.unanalyzable.is_some() {
        Ok(resolved)
    } else {
        Ok(Unanalyzable::Advise)
    }
}

pub fn prepare_rule_analysis(
    root: &Path,
    config: &mut NoMistakesConfig,
    visible: &[PathBuf],
    sources: &crate::codebase::ts_source::SourceStore,
) -> Result<()> {
    prepare_rule_analysis_with_support(root, config, visible, sources, SUPPORT)
}

/// The same preparation path permits a small fixture-backed test adopter.
#[doc(hidden)]
pub fn prepare_rule_analysis_with_support(
    root: &Path,
    config: &mut NoMistakesConfig,
    visible: &[PathBuf],
    sources: &crate::codebase::ts_source::SourceStore,
    support: &[RuleEffortSupport],
) -> Result<()> {
    config.materialize_analysis_defaults()?;
    let mut policies = Vec::new();
    let mut warnings = Vec::new();
    let mut fallbacks = Vec::new();
    for rule in &config.rules {
        if !rule.enabled {
            policies.push(None);
            continue;
        }
        let mut policy = config.requested_rule_analysis(rule)?;
        if policy.effort == Effort::Low {
            if let Some(adopter) = support.iter().find(|entry| entry.rule == rule.rule) {
                crate::config::v2::validate_low_alias(rule)?;
                let files = if adopter.partners.is_empty() {
                    Vec::new()
                } else {
                    application_files(root, config, rule, visible)?
                };
                for partner in adopter.partners {
                    let applications = config.rule_applications(partner);
                    let mut covered = crate::fx::fx_set();
                    for application in &applications {
                        if (adopter.partner_scope)(rule, application) {
                            covered.extend(application_files(root, config, application, visible)?);
                        }
                    }
                    let uncovered = files.iter().any(|file| {
                        !covered.contains(file)
                            // `.map_or(true, ..)` marks the file uncovered, falling back to max effort with a warning.
                            // ast-grep-ignore: no-discarded-source-read
                            || sources.read_path(file).map_or(true, |_| {
                                sources
                                    .suppressions_for_path(file)
                                    .is_none_or(|comments| comments.disables(partner))
                            })
                    });
                    if applications.is_empty() || uncovered {
                        warnings.push(format!(
                            "{}: effort low requires enabled partner `{partner}` covering this application's scope; falling back to max",
                            rule.name.as_deref().unwrap_or(&rule.rule)
                        ));
                        fallbacks.push(AnalysisFallback {
                            rule: rule.rule.clone(),
                            partner: (*partner).to_owned(),
                            requested: Effort::Low,
                            effective: Effort::Max,
                        });
                        policy.effort = Effort::Max;
                    }
                }
            } else {
                warnings.push(format!(
                    "{}: requested effort low; effective effort max because this rule has no low implementation",
                    rule.name.as_deref().unwrap_or(&rule.rule)
                ));
                policy.effort = Effort::Max;
            }
        }
        if policy.effort == Effort::Low
            && rule.rule == "postgres-require-query-annotation"
            && rule.options.get("trustedSqlTags").is_some()
        {
            warnings.push(format!(
                "{}: trustedSqlTags is deprecated and ignored at effort low; remove it: the literal leading /* name */ determines annotation for every tag",
                rule.name.as_deref().unwrap_or(&rule.rule)
            ));
        }
        policies.push(Some(policy));
    }
    for (rule, policy) in config.rules.iter_mut().zip(policies) {
        rule.resolved_analysis = policy;
    }
    config.analysis_warnings = warnings;
    config.analysis_fallbacks = fallbacks;
    Ok(())
}

fn application_files(
    root: &Path,
    config: &NoMistakesConfig,
    rule: &RuleDef,
    visible: &[PathBuf],
) -> Result<Vec<PathBuf>> {
    let (mut files, roots) = super::selected_rule_files_with_roots(root, config, rule, visible)?;
    // Rule-local include/exclude narrows the application beyond project targeting.
    let include = patterns(rule, "include")?;
    let workflow_timeouts = matches!(
        rule.rule.as_str(),
        "github-actions-job-timeouts" | "github-actions-step-timeouts"
    );
    let include = if workflow_timeouts {
        Some(super::configured_includes(
            include.unwrap_or_default(),
            super::github_actions_job_timeouts::DEFAULT_INCLUDE,
        ))
    } else {
        include
    };
    if let Some(include) = include {
        if !include.is_empty() {
            files = super::matching_files(root, &include, &files, &roots)?;
        }
    }
    // Workflow timeout parsers ignore options.exclude; only the generic rule
    // exclude field narrows them. Certification must use that same file universe.
    let exclude = if workflow_timeouts {
        None
    } else {
        patterns(rule, "exclude")?
    };
    if let Some(exclude) = exclude {
        let excluded: crate::fx::FxHashSet<_> =
            super::matching_files(root, &exclude, &files, &roots)?
                .into_iter()
                .collect();
        files.retain(|file| !excluded.contains(file));
    }
    Ok(files)
}

fn patterns(rule: &RuleDef, name: &str) -> Result<Option<Vec<String>>> {
    rule.options
        .get(name)
        .map(|value| {
            serde_yaml::from_value(value.clone())
                .map_err(|error| anyhow::anyhow!("{}: invalid options.{name}: {error}", rule.rule))
        })
        .transpose()
}

#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
#[path = "analysis_policy/tag_warning_tests.rs"]
mod tag_warning_tests;
#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod tests;
