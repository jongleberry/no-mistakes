use super::{PreparedSqlRelations, QualifierRow, RelationRow, SqlRelationsReport, UnresolvedRow};
use crate::codebase::analysis_session::AnalysisSession;
use crate::codebase::dependencies::extract::is_indexable;
use crate::codebase::dependencies::graph::TsFactLookup;
use crate::codebase::ts_source::facts::sql_relations::{add_target, selected_relations, Selection};
use crate::codebase::ts_source::facts::SqlRelationTargets;
use crate::codebase::ts_source::relative_slash_path;
use anyhow::Result;
use no_mistakes_postgres_engine::template_relations::{ParseFailure, TemplateRelationFacts};
use no_mistakes_postgres_sql::idents::relation_part_key;
use rayon::prelude::*;
use std::path::{Path, PathBuf};

impl PreparedSqlRelations {
    /// Have the request's fact pass read the named files it can. A file that is
    /// missing or not TS/JS stays out of it, and the report says why.
    pub fn add_targets(&self, targets: &mut SqlRelationTargets) -> Vec<PathBuf> {
        let files: Vec<_> = self
            .files
            .iter()
            .filter(|path| is_indexable(path) && path.is_file())
            .cloned()
            .collect();
        for path in &files {
            add_target(targets, path, &self.target);
        }
        files
    }

    pub(super) fn report(
        &self,
        session: &AnalysisSession,
        facts: Option<&dyn TsFactLookup>,
    ) -> Result<SqlRelationsReport> {
        // Looked up before the parallel read, which only reads what is missing.
        let collected: Vec<_> = (self.files.iter())
            .map(|path| (path, self.collected(facts, path)))
            .collect();
        let read: Vec<_> = collected
            .into_par_iter()
            .map(|(path, collected)| {
                let file = relative_slash_path(&self.root, path);
                (file, collected.map_or_else(|| self.read(session, path), Ok))
            })
            .collect();
        crate::invocation::check_timeout()?;
        let mut report = SqlRelationsReport::default();
        for (file, read) in read {
            if let Some(message) = &self.config_error {
                report.unresolved.push(UnresolvedRow {
                    file: file.clone(),
                    line: 1,
                    reason: "config-error",
                    message: Some(message.clone()),
                });
            }
            match read {
                Ok(Err(names)) => {
                    anyhow::bail!("invalid sql constant: {file} has no export named {names}")
                }
                Ok(Ok(facts)) => self.rows(&mut report, &file, facts),
                Err((reason, message)) => report.unresolved.push(UnresolvedRow {
                    file,
                    line: 1,
                    reason,
                    message,
                }),
            }
        }
        report.dynamic_relations.sort();
        report.relations.sort();
        report.relations.dedup();
        report.qualifiers.sort();
        report.unresolved.sort();
        Ok(report)
    }

    fn collected(&self, facts: Option<&dyn TsFactLookup>, path: &Path) -> Option<Selection> {
        let found = facts?.get_ts_facts(path)?.sql_relations.as_ref()?;
        let fact = found.iter().find(|fact| fact.target == self.target)?;
        Some(fact.facts.clone())
    }

    fn read(
        &self,
        session: &AnalysisSession,
        path: &Path,
    ) -> Result<Selection, (&'static str, Option<String>)> {
        if !is_indexable(path) {
            return Err(("unsupported-file", None));
        }
        let source = session
            .read_named_source(&self.root, path)
            .map_err(|error| {
                let detail = error.to_string();
                let message = crate::codebase::ts_source::SourceStore::is_skip_reason(&detail)
                    .then_some(detail);
                ("unreadable-file", message)
            })?;
        session
            .with_recovered_program(path, &source, |program, parsed, parse_error| {
                let failure = parse_error.map(|_| ParseFailure {
                    offset: no_mistakes_ts_facts::ast::current_diagnostic_offset(),
                });
                selected_relations(path, program, parsed, &self.target, failure)
            })
            .map_err(|_| ("unsupported-file", None))
    }

    fn rows(&self, report: &mut SqlRelationsReport, file: &str, facts: TemplateRelationFacts) {
        let file = || file.to_string();
        report
            .dynamic_relations
            .extend(
                facts
                    .dynamic_relations
                    .into_iter()
                    .map(|(line, member_path, access)| super::DynamicRelationRow {
                        file: file(),
                        line,
                        member_path,
                        access,
                    }),
            );
        report.relations.extend(
            facts
                .relations
                .into_iter()
                .filter(|row| self.keeps(row.schema.as_deref(), &row.name))
                .map(|row| RelationRow {
                    file: file(),
                    line: row.line,
                    relation: (row.schema.iter().chain([&row.name]))
                        .map(|part| relation_part_key(part))
                        .collect::<Vec<_>>()
                        .join("."),
                    access: row.access,
                }),
        );
        report
            .qualifiers
            .extend(
                facts
                    .qualifiers
                    .into_iter()
                    .map(|(line, qualifier)| QualifierRow {
                        file: file(),
                        line,
                        qualifier,
                    }),
            );
        report
            .unresolved
            .extend(
                facts
                    .unresolved
                    .into_iter()
                    .map(|(line, reason)| UnresolvedRow {
                        file: file(),
                        line,
                        reason: reason.code(),
                        message: None,
                    }),
            );
    }
}
