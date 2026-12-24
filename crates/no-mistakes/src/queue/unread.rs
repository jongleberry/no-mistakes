//! Queue source files that `check` could not read. A file that can change the
//! answer makes the check incomplete. Any other file is a warning. The findings
//! of the files that were read are kept in both cases.
use super::extract::FileFacts;
use super::extract_model::ProducerBinding;
use super::graph_model::{CheckFinding, ProjectReport};
use super::test_scope::ConfiguredTestScope;
use super::types::{Diagnostic, DiagnosticKind, Severity};
use super::{outcomes, relative_string};
use crate::codebase::analysis_session::AnalysisSession;
use crate::codebase::ts_resolver::ImportResolverFacade;
use crate::config::v2::NoMistakesConfig;
use no_mistakes_ts_facts::unread::Unread;
use std::collections::{BTreeSet, HashMap};
use std::path::{Path, PathBuf};

mod files;
mod jsx;
mod relevance;
pub(super) use files::{collect, failures, UnreadFile};
pub(super) use jsx::read_again;
use relevance::Relevance;

const SKIPPED: &str = "the queue checks skipped this file because it does not parse. No link to a queue was found in its text, so the other files are judged without it. This file itself is not checked until it parses.";

#[derive(Default)]
pub(super) struct UnreadOutcome {
    root: PathBuf,
    /// Files that can change the answer.
    blocking: Vec<UnreadFile>,
    /// Files that cannot.
    skipped: Vec<UnreadFile>,
    /// Enqueues that name a queue no file that was read defines.
    undefined_queue_sites: BTreeSet<(String, usize)>,
}

impl UnreadOutcome {
    pub(super) fn judge<R: ImportResolverFacade>(
        root: &Path,
        config: &NoMistakesConfig,
        session: &AnalysisSession,
        unread: Vec<UnreadFile>,
        facts: &HashMap<PathBuf, FileFacts>,
        (resolver, tests): (&R, &ConfiguredTestScope),
    ) -> Self {
        if unread.is_empty() {
            return Self::default();
        }
        let paths = unread.iter().map(|file| file.path.clone()).collect();
        let relevance = Relevance::new(root, config, facts, paths, (resolver, tests));
        let (mut blocking, mut skipped) = (Vec::new(), Vec::new());
        for mut file in unread {
            let can_change = !file.failure.is_syntax()
                || match session.read_source(&file.path) {
                    Ok(source) => relevance.can_change(&file.path, &source),
                    Err(error) => {
                        let failure = format!("{}; {error}", file.message());
                        file.failure = Unread::source(failure);
                        true
                    }
                };
            if can_change {
                blocking.push(file);
            } else {
                skipped.push(file);
            }
        }
        let undefined_queue_sites = if blocking.is_empty() {
            BTreeSet::new()
        } else {
            undefined_queue_sites(root, facts)
        };
        Self {
            root: root.to_path_buf(),
            blocking,
            skipped,
            undefined_queue_sites,
        }
    }

    pub(super) fn is_empty(&self) -> bool {
        self.blocking.is_empty() && self.skipped.is_empty()
    }

    /// Skipped files are no demand of this check, so a failure that another
    /// consumer records for one of them does not make the queues incomplete.
    pub(super) fn record(
        &self,
        session: &AnalysisSession,
        inputs: Vec<PathBuf>,
    ) -> anyhow::Result<()> {
        let skipped = self
            .skipped
            .iter()
            .map(|file| &file.path)
            .collect::<BTreeSet<_>>();
        let inputs = inputs
            .into_iter()
            .filter(|path| !skipped.contains(path))
            .collect::<Vec<_>>();
        outcomes::record_source_failures(session, inputs, failures(&self.blocking))
    }

    /// Name the skipped files, and turn the findings that a blocking file could
    /// disprove into abstentions.
    pub(super) fn apply(&self, report: &mut ProjectReport) {
        if !self.blocking.is_empty() {
            let unread = self
                .blocking
                .iter()
                .map(|file| relative_string(&self.root, &file.path))
                .collect::<Vec<_>>()
                .join(", ");
            let (unproven, kept) = std::mem::take(&mut report.check)
                .into_iter()
                .partition::<Vec<_>, _>(|finding| self.could_disprove(finding));
            report.check = kept;
            report
                .diagnostics
                .extend(unproven.into_iter().map(|finding| Diagnostic {
                    kind: if finding.is_standalone_policy() {
                        DiagnosticKind::PolicyAbstention
                    } else {
                        DiagnosticKind::CheckAbstention
                    },
                    severity: Severity::Warning,
                    message: format!(
                        "{} was not judged because {unread} could not be read",
                        finding.kind
                    ),
                    file: finding.file,
                    line: finding.line,
                }));
        }
        report
            .diagnostics
            .extend(self.skipped.iter().map(|file| Diagnostic {
                // Reported with and without producer or worker globs.
                kind: DiagnosticKind::PolicyAbstention,
                severity: Severity::Warning,
                file: relative_string(&self.root, &file.path),
                line: 1,
                message: SKIPPED.to_string(),
            }));
        report.diagnostics.sort();
        report.diagnostics.dedup();
    }

    fn could_disprove(&self, finding: &CheckFinding) -> bool {
        // The unread file can hold the other side of the queue.
        finding.kind.starts_with("unmatched-")
            // Or the `defaultJobOptions` of a queue that is only named here.
            || finding.kind == "missing-job-option"
                && self
                    .undefined_queue_sites
                    .contains(&(finding.file.clone(), finding.line))
    }
}

fn undefined_queue_sites(
    root: &Path,
    facts: &HashMap<PathBuf, FileFacts>,
) -> BTreeSet<(String, usize)> {
    let defined = facts
        .values()
        .flat_map(relevance::defined_queue_names)
        .collect::<BTreeSet<_>>();
    let mut sites = BTreeSet::new();
    for (path, file) in facts {
        for site in &file.job_option_sites {
            let by_name = !matches!(
                site.binding,
                Some(ProducerBinding::Named(_) | ProducerBinding::Local(_))
            );
            let name = site.queue_name.as_deref();
            if by_name && name.is_some_and(|name| !defined.contains(name)) {
                sites.insert((relative_string(root, path), site.line));
            }
        }
    }
    sites
}
