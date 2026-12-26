use super::hit;
use super::options::{CacheSpec, Options};
use super::output::proven_output_names;
use super::scan::{Field, Job, Step};
use super::text::{has_fragment, hash_args, norm_literal_path, path_entries};
use no_mistakes_rule_kernel::allow_usage::AuditContext;
use no_mistakes_rule_kernel::config::rules::entry_message::with_message;
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
use no_mistakes_rule_kernel::finding::RuleFinding;

mod messages;
use messages::{digest_message, missing_key, platform_message, restore_message};

pub(super) fn judge(
    rel: &str,
    jobs: &[Job],
    options: &Options,
    actions: &dyn Fn(&str) -> Option<String>,
    audit: AuditContext<'_>,
) -> AnalysisDiagnostics {
    let view = View { options, actions };
    let mut output = AnalysisDiagnostics::default();
    for job in jobs {
        for (index, step) in job.steps.iter().enumerate() {
            if !step
                .uses
                .as_deref()
                .is_some_and(super::text::is_cache_action)
            {
                continue;
            }
            let paths = step
                .path
                .as_ref()
                .map(|field| path_entries(&field.value))
                .unwrap_or_default();
            super::forbidden::check(
                rel,
                step,
                &paths,
                options,
                audit.message,
                &mut output.findings,
            );
            let before = output.findings.len();
            let before_advisories = output.advisories.len();
            let mut scoped = false;
            for cache in &options.caches {
                let path = norm_literal_path(&cache.path);
                if !paths.iter().any(|entry| entry == &path) {
                    continue;
                }
                scoped = true;
                judge_step(
                    rel,
                    step,
                    &job.steps[..index],
                    cache,
                    &path,
                    &view,
                    &mut output.findings,
                );
            }
            if scoped && options.forbid_broad_hash_files {
                super::broad_hash::check(rel, step, options, &mut output, audit);
            }
            if let Some(message) = audit.message {
                for finding in output.findings[before..]
                    .iter_mut()
                    .chain(&mut output.advisories[before_advisories..])
                {
                    finding.message =
                        with_message(Some(message), std::mem::take(&mut finding.message));
                }
            }
        }
    }
    output
}

struct View<'a> {
    options: &'a Options,
    actions: &'a dyn Fn(&str) -> Option<String>,
}

fn judge_step(
    rel: &str,
    step: &Step,
    earlier: &[Step],
    cache: &CacheSpec,
    path: &str,
    view: &View<'_>,
    findings: &mut Vec<RuleFinding>,
) {
    match step.key.as_ref() {
        None => findings.push(hit(rel, step.line, missing_key(path))),
        Some(key) if key.value.trim().is_empty() => {
            findings.push(hit(rel, key.line, missing_key(path)));
        }
        Some(key) => {
            let missing: Vec<_> = cache
                .key_parts
                .iter()
                .map(|part| part.trim())
                .filter(|part| !has_fragment(&key.value, part))
                .map(str::to_string)
                .collect();
            if !missing.is_empty() {
                findings.push(hit(rel, key.line, platform_message(path, &missing)));
            }
            if !digest_proven(&key.value, &cache.lockfile, earlier, view) {
                findings.push(hit(
                    rel,
                    key.line,
                    digest_message(
                        path,
                        &norm_literal_path(&cache.lockfile),
                        &key.value,
                        view.options,
                    ),
                ));
            }
        }
    }
    if view.options.reject_restore_keys && restore_present(step.restore_keys.as_ref()) {
        let line = step
            .restore_keys
            .as_ref()
            .map(|field| field.line)
            .unwrap_or(step.line);
        findings.push(hit(rel, line, restore_message(path)));
    }
}

fn digest_proven(key: &str, lockfile: &str, earlier: &[Step], view: &View<'_>) -> bool {
    if view.options.allow_hash_files
        && hash_args(key)
            .iter()
            .any(|arg| norm_literal_path(arg) == norm_literal_path(lockfile))
    {
        return true;
    }
    earlier.iter().any(|step| {
        shell_proves(step, key, lockfile)
            || super::local_action::proves(step, key, lockfile, view.actions)
    })
}

fn shell_proves(step: &Step, key: &str, lockfile: &str) -> bool {
    let Some(id) = step
        .id
        .as_deref()
        .map(str::trim)
        .filter(|id| !id.is_empty())
    else {
        return false;
    };
    let Some(run) = step.run.as_deref() else {
        return false;
    };
    proven_output_names(run, lockfile)
        .iter()
        .any(|name| has_fragment(key, &format!("steps.{id}.outputs.{name}")))
}

fn restore_present(field: Option<&Field>) -> bool {
    field.is_some_and(|field| field.value.lines().any(|line| !line.trim().is_empty()))
}

#[cfg(test)]
mod tests;
