use super::{
    stale_finding, AllowUsage, ConfigAnchor, DisableDirectivePolicy, NoMistakesConfig, RuleFinding,
    SourceStore,
};
use crate::config::source_locations::ConfigPath;
use crate::queue::boundary::QueueAudit;
use std::path::Path;
use std::sync::atomic::Ordering;

#[derive(Default)]
pub struct QueueAuditResult {
    pub findings: Vec<RuleFinding>,
    profiles: std::collections::BTreeSet<String>,
}

impl QueueAuditResult {
    pub fn complete(self, config: &NoMistakesConfig) -> Vec<RuleFinding> {
        if !self.profiles.is_empty() {
            config
                .unused_allow_policies
                .complete_queue_audits(self.profiles);
        }
        self.findings
    }
}

pub(crate) fn prepare(config: &NoMistakesConfig) -> Option<QueueAudit> {
    let queues = &config.queues;
    let state = queues
        .job_state_as_record
        .as_ref()
        .map_or(0, |p| p.allow_paths.len());
    let retention = queues
        .unbounded_job_retention
        .as_ref()
        .filter(|p| p.is_enabled())
        .map_or(0, |p| p.allow_paths.len());
    (config
        .report_unused_allow_entries
        .unwrap_or(DisableDirectivePolicy::Advise)
        != DisableDirectivePolicy::Ignore
        && (state + retention > 0 || config.baseline_ratchet.is_some()))
    .then(|| QueueAudit {
        state: AllowUsage::new(state),
        retention: AllowUsage::new(retention),
        incomplete: false.into(),
    })
}

pub(crate) fn finish(
    root: &Path,
    config: &NoMistakesConfig,
    sources: &SourceStore,
    audit: &QueueAudit,
    files: &[std::path::PathBuf],
    test_scope: &dyn crate::queue::TestScopeMatcher,
) -> QueueAuditResult {
    if audit.incomplete.load(Ordering::Relaxed) {
        return QueueAuditResult::default();
    }
    // Queue seed filtering has already examined every discovered source. An
    // inventory file outside discovery has no such proof, even for a clean seed.
    let checked: crate::fx::PathSet = files.iter().cloned().collect();
    let inventory = sources.inventory().paths();
    let mut any = false;
    for path in inventory
        .iter()
        .filter(|path| crate::codebase::dependencies::extract::is_indexable(path))
    {
        if !checked.contains(path) {
            return QueueAuditResult::default();
        }
        if !test_scope.is_match(root, path) {
            any = true;
        }
    }
    if !any {
        return QueueAuditResult::default();
    }
    let mut out = QueueAuditResult::default();
    let mut emit = |rule: &str, key: &str, selectors: &[String], usage: &AllowUsage| {
        // Keep the profile stable when the last selector disappears.
        let file = config
            .loaded_config_path
            .relative_to(root)
            .unwrap_or_default();
        let profile = format!(
            "allow-audit:queues:{}",
            crate::check_ratchet::fingerprint([file.as_str(), key])
        );
        if config.baseline_ratchet.is_some()
            && config
                .report_unused_allow_entries
                .unwrap_or(DisableDirectivePolicy::Advise)
                == DisableDirectivePolicy::Advise
        {
            out.profiles.insert(profile.clone());
        }
        for index in usage.unused() {
            let (anchor, line) = queue_entry(root, config, sources, key, index);
            let finding = stale_finding(
                &anchor,
                (
                    &config.unused_allow_policies,
                    config
                        .report_unused_allow_entries
                        .unwrap_or(DisableDirectivePolicy::Advise),
                ),
                rule,
                "allowPaths",
                selectors[index].clone(),
                line,
            );
            if out.profiles.contains(&profile) {
                config
                    .unused_allow_policies
                    .record_profile(&finding, &profile);
            }
            out.findings.push(finding);
        }
    };
    if let Some(policy) = &config.queues.job_state_as_record {
        emit(
            "job-state-as-record",
            "jobStateAsRecord",
            &policy.allow_paths,
            &audit.state,
        );
    }
    if let Some(policy) = config
        .queues
        .unbounded_job_retention
        .as_ref()
        .filter(|p| p.is_enabled())
    {
        emit(
            "unbounded-job-retention",
            "unboundedJobRetention",
            &policy.allow_paths,
            &audit.retention,
        );
    }
    out
}

fn queue_entry(
    root: &Path,
    config: &NoMistakesConfig,
    sources: &SourceStore,
    key: &str,
    index: usize,
) -> (ConfigAnchor, usize) {
    let entry = ConfigPath::default()
        .key("queues")
        .key(key)
        .key("allowPaths")
        .index(index);
    let Some(loaded) = config.loaded_config_path.0.as_deref() else {
        return (ConfigAnchor::fallback(), 1);
    };
    let (path, local) = config
        .config_provenance
        .origin(&entry)
        .unwrap_or((loaded, entry));
    let line = sources
        .config_locations(path)
        .and_then(|locations| locations.line(&local))
        .unwrap_or(1);
    let file = crate::codebase::ts_source::relative_slash_path(root, path);
    (ConfigAnchor::at_file(file), line)
}
