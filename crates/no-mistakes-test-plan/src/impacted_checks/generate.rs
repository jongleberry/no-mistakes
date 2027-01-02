//! Report generation for `impacted-checks`: reuse one prepared test-plan
//! request across frameworks and apply the configured generic checks.

use super::{CheckCommand, ImpactedChecksArgs, ImpactedChecksReport};
use anyhow::Result;
use no_mistakes_core::tests::{TestFramework, Warning};

mod args;
mod entrypoints;
pub(super) mod generic;
mod prepare;
mod skills;
mod test_checks;
pub(super) use args::plan_args_for;
use args::{discover_phase, select_phase};
pub(super) use generic::{dedupe_warnings, generic_checks, merge_generic_checks};
use prepare::prepare_impacted_checks;
use skills::{impacted_skills, SkillSignals};

#[derive(Debug, Default, PartialEq, Eq)]
pub struct PlanStats {
    pub framework_discoveries: usize,
    pub graph_builds: usize,
}

/// Compute the impacted-checks report (shared by the CLI and N-API).
pub fn generate_impacted_checks(args: &ImpactedChecksArgs) -> Result<ImpactedChecksReport> {
    Ok(generate_impacted_checks_with_stats(args)?.0)
}

pub fn generate_impacted_checks_with_stats(
    args: &ImpactedChecksArgs,
) -> Result<(ImpactedChecksReport, PlanStats)> {
    let mut timing = super::timing::TimingTracker::new(false, false);
    generate_impacted_checks_with_timing(args, &mut timing)
}

pub fn generate_impacted_checks_with_timing(
    args: &ImpactedChecksArgs,
    timing: &mut super::timing::TimingTracker,
) -> Result<(ImpactedChecksReport, PlanStats)> {
    no_mistakes_core::ast::with_request_parse_cache(|| {
        generate_impacted_checks_with_timing_and_cache(args, timing)
    })
}

fn generate_impacted_checks_with_timing_and_cache(
    args: &ImpactedChecksArgs,
    timing: &mut super::timing::TimingTracker,
) -> Result<(ImpactedChecksReport, PlanStats)> {
    let prepared = timing.run_phase("prepare", || prepare_impacted_checks(args))?;
    let frameworks = prepared.frameworks.clone();

    let mut checks: Vec<CheckCommand> = Vec::new();
    let mut warnings: Vec<Warning> = prepared.unknown_files().to_vec();
    warnings.extend_from_slice(prepared.source_store().auto_import_warnings());
    let mut fallback_triggered = false;
    let mut framework_files: Vec<(TestFramework, Vec<String>)> = Vec::new();

    if !args.generic_only || prepared.prepared_request().is_some() {
        warnings.extend(crate::unresolved_config::package_warnings(
            prepared.root(),
            prepared.config(),
            &prepared.source_store(),
            prepared.prepared_request(),
            frameworks.contains(&TestFramework::Cargo),
            &prepared.changed_files,
        )?);
    }
    if let Some(request) = prepared.prepared_request() {
        if !frameworks.is_empty() {
            for framework in &frameworks {
                timing.run_phase(discover_phase(*framework), || {
                    request.discover_tests(*framework).map(|_| ())
                })?;
            }

            let mut ordinary_misses = Vec::new();
            let mut covered = std::collections::HashSet::new();
            for framework in &frameworks {
                let framework_args = plan_args_for(args, Some(*framework));
                let phase = select_phase(*framework);
                let started = timing.start_phase(phase);
                let plan_result = crate::plan::generate_plan_with_prepared(
                    &framework_args,
                    request,
                    Some(timing),
                );
                let plan = timing.finish_phase_result(phase, started, plan_result)?;
                fallback_triggered |= plan.fallback_triggered;
                if plan.fallback_triggered {
                    for file in &plan.changed_files {
                        if no_mistakes_core::tests::lockfile_changes::native_framework(file)
                            == Some(*framework)
                        {
                            covered.insert(file.clone());
                        }
                    }
                }
                let selected_from = checks.len();
                test_checks::append_test_checks(&mut checks, &plan);
                if checks.len() > selected_from {
                    let files = checks[selected_from..]
                        .iter()
                        .flat_map(|check| check.files.iter().cloned());
                    framework_files.push((*framework, files.collect()));
                }
                for test in plan.selected_tests {
                    covered.insert(test.test_file);
                    covered.extend(test.reasons.into_iter().map(|reason| reason.changed_file));
                }
                for mut warning in plan.warnings {
                    match (*framework, warning.r#type.as_str()) {
                        // Package coverage was checked once across all active frameworks.
                        (_, "unconfigured-language") => continue,
                        // Another runner cannot establish coverage of changed gems.
                        (TestFramework::Rails, "unaccounted-change")
                        | (_, "runner-environment-unaccounted" | "typescript-config-unaccounted") =>
                        {
                            warning.message = format!("{framework:?}: {}", warning.message);
                        }
                        (TestFramework::Cargo, "cargo-bench-skipped") => {
                            covered.insert(warning.file.clone());
                        }
                        (_, "unaccounted-change") => {
                            ordinary_misses.push(warning);
                            continue;
                        }
                        _ => {
                            if no_mistakes_core::tests::lockfile_changes::native_framework(
                                &warning.file,
                            ) == Some(*framework)
                            {
                                covered.insert(warning.file.clone());
                            }
                        }
                    }
                    warnings.push(warning);
                }
            }
            // Only a miss shared by all plans is a repository-wide miss.
            warnings.extend(
                ordinary_misses
                    .into_iter()
                    .filter(|warning| !covered.contains(&warning.file)),
            );
        }
    }

    let (generic, generic_warnings) = timing.run_phase("generic-checks", || {
        let sources = prepared.source_store();
        generic_checks(
            Some((prepared.root(), &sources)),
            prepared.config(),
            &prepared.changed_files,
            &prepared.missing,
            args.skip_always,
            prepared.prepared_request(),
        )
    })?;
    warnings.extend(generic_warnings);
    // `entrypoints` can build the graph when no plan did.
    if let Some(request) = prepared.prepared_request() {
        crate::python_warnings::append_python_import_warnings(request, &mut warnings);
    }
    let graph_builds = prepared
        .prepared_request()
        .map_or(0, |request| usize::from(request.graph_is_initialized()));
    // Rule-named checks sharing one command merge into one report entry; keep their names here.
    let generic_for_skills = generic.clone();
    let checks = merge_generic_checks(prepared.config(), checks, generic);
    let skills = impacted_skills(&SkillSignals {
        config: prepared.config(),
        changed_files: &prepared.changed_files,
        framework_files: &framework_files,
        generic_checks: &generic_for_skills,
    });

    let stats = prepared.stats();
    debug_assert_eq!(stats.graph_builds, graph_builds);
    let mut report = ImpactedChecksReport {
        changed_files: prepared.reported_changes(),
        checks,
        warnings: dedupe_warnings(warnings),
        fallback_triggered,
        empty_result: None,
        skills,
    };
    report.empty_result = no_mistakes_impacted_checks::empty_result(&report);
    Ok((report, stats))
}

#[cfg(test)]
#[path = "generate/tests.rs"]
mod tests;

#[cfg(test)]
#[path = "generate/short_circuit_tests.rs"]
mod short_circuit_tests;
