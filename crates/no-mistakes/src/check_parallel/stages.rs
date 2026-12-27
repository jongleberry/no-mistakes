use super::{DomainCheckInputs, DomainResults, GraphStage};
use crate::check_tasks::CheckTask;
use crate::codebase::rules::{allow_audit::QueueAuditResult, RuleFinding};

use anyhow::Result;
use no_mistakes_rule_kernel::run::finalize_findings;

pub(super) fn rules(
    i: &DomainCheckInputs<'_>,
    stage: GraphStage,
) -> Result<CheckTask<Vec<RuleFinding>>> {
    crate::check_tasks::run_rules_stage(
        stage,
        no_mistakes::codebase::rules::PreparedRulesCheck {
            session: i.session.clone(),
            root: i.root,
            config_path: i.config_path.as_deref(),
            tsconfig_path: i.tsconfig_path.as_deref(),
            shared: i.facts,
            prepared_playwright: i.prepared_playwright,
            config: i.config,
            prepared_graph: i.prepared_graph,
            prepared_tsconfig: i.prepared_tsconfig,
            prepared_tsconfig_catalog: i.prepared_tsconfig_catalog,
            prepared_vitest_projects: i.vitest_projects,
            prepared_playwright_projects: i.playwright_projects,
            inferred_roots: Some(i.inferred_roots),
            sources: Some(i.sources.as_ref()),
        },
        i.dependency_graph.as_deref(),
        i.sources.as_ref(),
        i.defer_suppression,
    )
}

#[derive(Default)]
pub(crate) struct Pending {
    pub(super) audit: Option<QueueAuditResult>,
}

impl Pending {
    pub(crate) fn finish(
        self,
        i: &DomainCheckInputs<'_>,
        results: &mut DomainResults,
    ) -> Result<()> {
        let Ok(task) = &mut results.2 else {
            return Ok(());
        };
        if task.warning.is_some() {
            return Ok(());
        }
        let tail = rules(i, GraphStage::Postgres)?;
        if tail.warning.is_some() {
            *task = tail;
            return Ok(());
        }
        task.duration += tail.duration;
        task.findings.extend(tail.findings);
        task.suppression_sources.extend(tail.suppression_sources);
        task.pre_suppressed.extend(tail.pre_suppressed);
        task.advisories.extend(tail.advisories);
        let sorted = finalize_findings(
            std::mem::take(&mut task.findings),
            std::mem::take(&mut task.suppression_sources),
            std::mem::take(&mut task.advisories),
        );
        task.findings = sorted.findings;
        task.suppression_sources = sorted.suppression_sources;
        task.advisories = sorted.advisories;
        if let Some(audit) = self.audit.filter(|_| i.session.check_failures().is_empty()) {
            let findings = audit.complete(i.config);
            task.suppression_sources
                .extend(std::iter::repeat_n(None, findings.len()));
            task.findings.extend(findings);
        }
        Ok(())
    }
}
