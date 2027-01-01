use super::super::extract_model::{
    FileFacts, JobOptionFinding, JobOptionSite, RetentionValue, UnboundedRetentionPolicy,
};
use super::defaults_index::{resolved_default_queue_name, resolved_evidence, DefaultsIndex};
use crate::boundary::Allowance;
use no_mistakes_rule_kernel::config::queues::JobRetentionKey;
use std::path::{Path, PathBuf};

const CALL_OPTIONS_OPEN: &str =
    "unbounded-job-retention was not judged for call options because a required retention value is not statically known";
const DEFAULTS_OPEN: &str =
    "unbounded-job-retention was not judged for missing options because defaultJobOptions is not statically known";

#[derive(Default)]
pub(super) struct SiteJudgment {
    pub finding: Option<RetentionNote>,
    pub abstentions: [Option<&'static str>; 2],
}
pub(super) struct RetentionNote {
    pub path: PathBuf,
    pub finding: JobOptionFinding,
}

pub(super) fn judge_file_defaults(
    path: &Path,
    file: &FileFacts,
    policy: &UnboundedRetentionPolicy,
    allow: &Allowance,
    mut on_unknown: impl FnMut(usize),
) -> Vec<RetentionNote> {
    let mut out = Vec::new();
    let unbound = &file.class_fields.unbound_defaults;
    for defaults in file.queue_defaults.iter().chain(unbound) {
        let settled = file.factory_defaults.settled.get(&defaults.declaration);
        let required = policy
            .require
            .iter()
            .copied()
            .filter(|&key| !settled.is_some_and(|settled| settled.get(key).is_some()))
            .collect::<Vec<_>>();
        let evidence = resolved_evidence(file, defaults);
        if required
            .iter()
            .any(|&key| match evidence.retention.get(key) {
                Some(RetentionValue::Unknown) => true,
                None => evidence.open,
                _ => false,
            })
            && !allow.abstains()
        {
            on_unknown(defaults.line);
        }
        let queue_name = resolved_default_queue_name(file, defaults);
        let false_keys = required
            .into_iter()
            .filter(|&key| evidence.retention.get(key) == Some(RetentionValue::Unbounded))
            .collect::<Vec<_>>();
        if false_keys.is_empty() || allow.suppresses() {
            continue;
        }
        out.push(RetentionNote {
            path: path.to_path_buf(),
            finding: JobOptionFinding {
                kind: "unbounded-job-retention".to_string(),
                line: defaults.line,
                queue_file: Some(path.to_path_buf()),
                queue_name,
                job: None,
                message: format!(
                    "defaultJobOptions keeps {} without a bound",
                    format_keys(&false_keys)
                ),
            },
        });
    }
    out
}

/// A receiver without a known name is judged only when its own file shows a queue.
pub(super) fn judges(path: &Path, site: &JobOptionSite, defaults: &DefaultsIndex) -> bool {
    let unresolved = site.binding.is_some() && site.queue_name.is_none();
    !unresolved || defaults.has_unresolved_queue(path, site)
}

pub(super) fn judge_site(
    path: &Path,
    site: &JobOptionSite,
    policy: &UnboundedRetentionPolicy,
    allow: &Allowance,
    defaults: &DefaultsIndex,
) -> SiteJudgment {
    if !judges(path, site, defaults) {
        if policy
            .require
            .iter()
            .any(|&key| site.evidence.retention.get(key) != Some(RetentionValue::Bounded))
        {
            allow.abstains();
        }
        return SiteJudgment::default();
    }
    use crate::facts::wrapper::OptionSource;
    let (mut explicit_unbounded, mut unset) = (Vec::new(), Vec::new());
    let mut unknown_call_options = false;
    let mut unknown_defaults = false;
    for &key in &policy.require {
        match (site.evidence.retention.get(key), site.evidence.open) {
            (Some(RetentionValue::Unbounded), _) if site.source == OptionSource::Sender => {}
            (Some(RetentionValue::Unbounded), _) => explicit_unbounded.push(key),
            (Some(RetentionValue::Bounded), _) => {}
            (None, _) if site.source == OptionSource::Body => {}
            (Some(RetentionValue::Unknown), _) | (None, true) => unknown_call_options = true,
            (None, false) => {
                let evidence = if site.ambiguous_defaults {
                    None
                } else {
                    defaults.lookup_evidence(site).and_then(Result::ok)
                };
                match evidence.map(|def| (def.retention.get(key), def.open)) {
                    Some((Some(RetentionValue::Bounded | RetentionValue::Unbounded), _)) => {}
                    Some((None, false)) => unset.push(key),
                    _ => unknown_defaults = true,
                }
            }
        }
    }
    if (unknown_call_options || unknown_defaults) && allow.abstains() {
        return SiteJudgment::default();
    }
    if allow.allowed() {
        if !explicit_unbounded.is_empty() || !unset.is_empty() {
            allow.suppresses();
        }
        return SiteJudgment::default();
    }
    let finding = (!(explicit_unbounded.is_empty() && unset.is_empty())).then(|| RetentionNote {
        path: path.to_path_buf(),
        finding: JobOptionFinding {
            kind: "unbounded-job-retention".to_string(),
            line: site.line,
            queue_file: site.queue_file.clone(),
            queue_name: site.queue_name.clone(),
            job: site.job.clone(),
            message: format_producer_message(&explicit_unbounded, &unset),
        },
    });
    SiteJudgment {
        finding,
        abstentions: [
            unknown_call_options.then_some(CALL_OPTIONS_OPEN),
            unknown_defaults.then_some(DEFAULTS_OPEN),
        ],
    }
}

pub(super) fn covered_keys(
    policy: Option<&UnboundedRetentionPolicy>,
    allow: &Allowance,
) -> Vec<&'static str> {
    let Some(policy) = policy.filter(|policy| policy.is_enabled()) else {
        return Vec::new();
    };
    if allow.allowed() {
        return Vec::new();
    }
    policy.require.iter().map(|key| key.as_str()).collect()
}

fn format_keys(keys: &[JobRetentionKey]) -> String {
    keys.iter()
        .map(|key| key.as_str())
        .collect::<Vec<_>>()
        .join(", ")
}

pub(super) fn format_producer_message(
    explicit_unbounded: &[JobRetentionKey],
    unset: &[JobRetentionKey],
) -> String {
    let mut parts = Vec::new();
    if !explicit_unbounded.is_empty() {
        parts.push(format!(
            "{} kept without a bound",
            format_keys(explicit_unbounded)
        ));
    }
    if !unset.is_empty() {
        parts.push(format!("{} unset", format_keys(unset)));
    }
    // A value on the call wins, so the queue default cannot bound an explicit one.
    let place = if explicit_unbounded.is_empty() {
        "on this call or in the queue's defaultJobOptions"
    } else {
        "on this call"
    };
    format!(
        "unbounded job retention: {}; set a count or an age {place}",
        parts.join("; ")
    )
}
