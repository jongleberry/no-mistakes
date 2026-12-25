//! Queue source files that `check` could not read. With producer or worker globs
//! each of them makes the check incomplete. When only the policies run, a file
//! that cannot change their answer is a warning. The findings of the files that
//! were read are kept in every case.
use super::extract::FileFacts;
use super::graph_model::ProjectReport;
use super::test_scope::ConfiguredTestScope;
use super::types::{Diagnostic, DiagnosticKind, Severity};
use super::{globs, outcomes, relative_string};
use crate::codebase::analysis_session::AnalysisSession;
use crate::codebase::ts_resolver::ImportResolverFacade;
use crate::config::v2::NoMistakesConfig;
use no_mistakes_ts_facts::unread::Unread;
use std::collections::{BTreeSet, HashMap};
use std::path::{Path, PathBuf};

mod disprove;
mod files;
mod jsx;
mod relevance;
use disprove::Disprovable;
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
    disprovable: Disprovable,
}

impl UnreadOutcome {
    pub(super) fn judge<R: ImportResolverFacade>(
        root: &Path,
        config: &NoMistakesConfig,
        session: &AnalysisSession,
        unread: Vec<UnreadFile>,
        (extracted, facts): (&HashMap<PathBuf, FileFacts>, &HashMap<PathBuf, FileFacts>),
        (resolver, tests): (&R, &ConfiguredTestScope),
    ) -> Self {
        if unread.is_empty() {
            return Self::default();
        }
        if globs::topology_configured(config) {
            return Self {
                root: root.to_path_buf(),
                blocking: unread,
                skipped: Vec::new(),
                disprovable: Disprovable::new(root, facts),
            };
        }
        let paths = unread.iter().map(|file| file.path.clone()).collect();
        let relevance = Relevance::new(root, config, (extracted, facts), paths, (resolver, tests));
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
        Self {
            root: root.to_path_buf(),
            blocking,
            skipped,
            disprovable: Disprovable::new(root, facts),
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

    /// Files that can disprove findings. Only the policies were judged without
    /// the skipped files: the worker of an unmatched producer can be in any file.
    fn doubts(&self, policy: bool) -> String {
        let skipped = self.skipped.iter().filter(|_| !policy);
        let files = self.blocking.iter().chain(skipped);
        files
            .map(|file| relative_string(&self.root, &file.path))
            .collect::<Vec<_>>()
            .join(", ")
    }

    /// Name the skipped files, and turn the findings that an unread file could
    /// disprove into abstentions.
    pub(super) fn apply(&self, report: &mut ProjectReport) {
        let (policy, other) = (self.doubts(true), self.doubts(false));
        for finding in std::mem::take(&mut report.check) {
            let (unread, kind) = if finding.is_standalone_policy() {
                (&policy, DiagnosticKind::PolicyAbstention)
            } else {
                (&other, DiagnosticKind::CheckAbstention)
            };
            if unread.is_empty() || !self.disprovable.contains(&finding) {
                report.check.push(finding);
                continue;
            }
            report.diagnostics.push(Diagnostic {
                kind,
                severity: Severity::Warning,
                message: format!(
                    "{} was not judged because {unread} could not be read",
                    finding.kind
                ),
                file: finding.file,
                line: finding.line,
            });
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
}
