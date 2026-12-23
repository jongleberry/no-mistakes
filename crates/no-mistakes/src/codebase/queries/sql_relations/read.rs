use super::{PreparedSqlRelations, QualifierRow, RelationRow, SqlRelationsReport, UnresolvedRow};
use crate::codebase::analysis_session::AnalysisSession;
use crate::codebase::dependencies::extract::is_indexable;
use crate::codebase::ts_source::relative_slash_path;
use anyhow::Result;
use no_mistakes_postgres_engine::template_relations::{template_relations, TemplateRelationFacts};
use no_mistakes_postgres_sql::idents::relation_part_key;
use rayon::prelude::*;
use std::path::Path;

impl PreparedSqlRelations {
    pub(super) fn report(&self, session: &AnalysisSession) -> Result<SqlRelationsReport> {
        let read: Vec<_> = self
            .files
            .par_iter()
            .map(|path| {
                let file = relative_slash_path(&self.root, path);
                (file, self.read(session, path))
            })
            .collect();
        crate::invocation::check_timeout()?;
        let mut report = SqlRelationsReport::default();
        for (file, read) in read {
            match read {
                Ok(facts) => self.rows(&mut report, &file, facts),
                Err(reason) => report.unresolved.push(UnresolvedRow {
                    file,
                    line: 1,
                    reason,
                }),
            }
        }
        report.relations.sort();
        report.relations.dedup();
        report.qualifiers.sort();
        report.unresolved.sort();
        Ok(report)
    }

    fn read(
        &self,
        session: &AnalysisSession,
        path: &Path,
    ) -> Result<TemplateRelationFacts, &'static str> {
        if !is_indexable(path) {
            return Err("unsupported-file");
        }
        let source = session.read_source(path).map_err(|_| "unreadable-file")?;
        Ok(template_relations(path, &source, &self.tags))
    }

    fn rows(&self, report: &mut SqlRelationsReport, file: &str, facts: TemplateRelationFacts) {
        let file = || file.to_string();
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
                    }),
            );
    }
}
