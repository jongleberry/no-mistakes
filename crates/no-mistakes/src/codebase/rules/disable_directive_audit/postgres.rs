use super::analysis_gaps::AnalysisGaps;
use super::{
    relative_slash_path, BTreeMap, BTreeSet, ConsumedDisableDirective, DirectiveAudit,
    DirectiveStatus, DisableDirectivePolicy, NoMistakesConfig, Path, PathBuf, PreparedComment,
    PreparedDisableDirectives, Result, SourceStore,
};
use crate::codebase::check_facts::CheckFactMap;
#[doc(hidden)]
pub mod locations;
use crate::codebase::ts_source::{
    disable_directives, has_disable_comment, project_directive as project, DisableDirective,
};
use locations::{collect, SqlText};
use rayon::prelude::*;

#[doc(hidden)]
pub struct AuditScope<'a> {
    #[doc(hidden)]
    pub root: &'a Path,
    #[doc(hidden)]
    pub rule: &'a str,
    #[doc(hidden)]
    pub selected: &'a BTreeSet<PathBuf>,
    #[doc(hidden)]
    pub sources: &'a SourceStore,
    #[doc(hidden)]
    pub selector_skipped: &'a BTreeMap<PathBuf, super::SharedRules>,
}

impl PreparedDisableDirectives {
    #[doc(hidden)]
    pub fn findings_with_postgres(
        &self,
        config: &NoMistakesConfig,
        files: &[PathBuf],
        sources: &SourceStore,
        facts: &CheckFactMap,
        consumed: &[ConsumedDisableDirective],
        session: &crate::codebase::analysis_session::AnalysisSession,
    ) -> Result<DirectiveAudit> {
        let unparsed_files: BTreeSet<String> = facts
            .ts
            .iter()
            .filter(|(_, file_facts)| file_facts.parse_error.is_some())
            .map(|(path, _)| relative_slash_path(&self.root, path))
            .collect();
        let gaps = AnalysisGaps::new(&self.root, session, unparsed_files);
        let mut consumed = std::borrow::Cow::Borrowed(consumed);
        if let Some(sink) = &facts.baseline_sql_gaps {
            let exemptions = sink.consumed.lock().unwrap();
            if !exemptions.is_empty() {
                consumed.to_mut().extend(exemptions.iter().cloned());
            }
        }
        let mut audit = self.audit_consumed(&consumed, &gaps);
        let mut comments = Vec::new();
        for rule_id in crate::codebase::postgres::PREPARED_EMBEDDED_SQL_RULE_IDS {
            for (ordinal, rule) in config.rule_applications(rule_id).into_iter().enumerate() {
                let scoped = NoMistakesConfig {
                    rules: vec![rule.clone()],
                    ..config.clone()
                };
                let pg = crate::codebase::postgres_analysis::hooks();
                let profiles = (pg.configured_embedded_sql_options)(&scoped, &[*rule_id])?;
                let selected = super::super::selected_rule_files(&self.root, config, rule, files)?;
                let selected: BTreeSet<_> = selected.into_iter().collect();
                let scope = AuditScope {
                    root: &self.root,
                    rule: rule_id,
                    selected: &selected,
                    sources,
                    selector_skipped: &self.selector_skipped,
                };
                let extra: Vec<_> = selected
                    .par_iter()
                    .flat_map_iter(|path| {
                        let mut comments = Vec::new();
                        for site in (pg.collect_directive_sql_sites)(
                            facts, path, rule_id, ordinal, &profiles, sources,
                        ) {
                            collect(
                                &mut comments,
                                &scope,
                                path,
                                SqlText {
                                    sql: &site.sql,
                                    positions: &site.positions,
                                    base: site.base,
                                },
                            );
                        }
                        comments
                    })
                    .collect();
                for comment in extra {
                    if comment.directive.kind
                        == no_mistakes_rule_kernel::suppression::SuppressionDirectiveKind::Line
                    {
                        audit.template_hints.insert((
                            comment.file,
                            comment.rule,
                            comment.directive.line,
                        ));
                    } else {
                        comments.push(comment);
                    }
                }
            }
        }
        if config.report_unused_disable_directives == DisableDirectivePolicy::Ignore {
            comments.retain(|comment| matches!(comment.status, DirectiveStatus::Unknown));
        }
        if comments.is_empty() {
            return Ok(audit);
        }
        let sql = Self {
            deferred_duplicate_bodies: Vec::new(),
            deferred_javascript: Vec::new(),
            baseline_paths: Default::default(),
            selector_skipped: Default::default(),
            root: self.root.clone(),
            comments,
            read_failures: Vec::new(),
        }
        .audit_consumed(&consumed, &gaps);
        audit.findings.extend(sql.findings);
        audit
            .incomplete_unused_paths
            .extend(sql.incomplete_unused_paths);
        super::super::sort_findings(&mut audit.findings);
        Ok(audit)
    }
}
