use super::super::{
    query_annotation, sql_identifier_syntax, EmbeddedSqlFileFacts, EmbeddedSqlOptions,
};
use crate::codebase::check_facts::{CheckFactPlan, CheckFileFacts, SqlSourcePrerequisites};
use crate::codebase::postgres_analysis::FilePayload;
use std::{
    path::Path,
    sync::{Arc, LazyLock},
};
mod collect;
pub(crate) use collect::{collect_program, failed_source, recover_program};
use no_mistakes_postgres_engine::lock_reason::LockReasonSyntax;
#[path = "file/program_annotation.rs"]
mod annotation;
#[path = "file/program_embedded.rs"]
pub(crate) mod embedded;
#[path = "file/program_heads.rs"]
mod heads;
#[path = "file/importer_evidence.rs"]
pub(super) mod importer_evidence;
mod sql_identifier;
pub(crate) use sql_identifier::policy_selected;

#[derive(Default)]
pub(crate) struct PostgresFileFacts {
    pub(crate) caller_alias: super::caller_alias::Evidence,
    pub(crate) ratchet_profiles: std::collections::BTreeMap<EmbeddedSqlOptions, (bool, bool)>,
    pub(crate) ratchet_calls: super::super::ratchet::CallFingerprints,
    pub(crate) embedded_sql: Vec<(EmbeddedSqlOptions, Arc<EmbeddedSqlFileFacts>)>,
    pub(crate) query_annotation: Vec<(
        EmbeddedSqlOptions,
        query_annotation::QueryAnnotationFileFacts,
    )>,
    pub(crate) query_annotation_heads: Option<Arc<query_annotation::heads::AnnotationHeads>>,
    pub(crate) lock_reason_syntax: Option<LockReasonSyntax>,
    pub(crate) sql_identifier_syntax: sql_identifier_syntax::FileFacts,
    pub(crate) raw_sql_literals: Vec<(
        Vec<no_mistakes_postgres_engine::sql_statement_policy::RawSqlExemptCall>,
        Vec<super::super::raw_sql_literals::RawSqlLiteralSite>,
    )>,
    /// `None` when the module's program was not read for it.
    pub(crate) importer_evidence: Option<importer_evidence::Evidence>,
}

/// Suppression, lock syntax and ratchet selection have consumed the rule IDs.
/// Keep the span policy in the comparison: relative projection can still use it.
/// Compare the complete result, since equal calls alone do not imply equal helpers.
fn share_profiles(
    profiles: Vec<(EmbeddedSqlOptions, EmbeddedSqlFileFacts)>,
) -> Vec<(EmbeddedSqlOptions, Arc<EmbeddedSqlFileFacts>)> {
    let mut shared: Vec<(_, Arc<_>)> = Vec::with_capacity(profiles.len());
    for (options, mut facts) in profiles {
        facts.postgres_rule_ids = Vec::new();
        let record = shared
            .iter()
            .find(|(_, prior)| **prior == facts)
            .map_or_else(|| Arc::new(facts), |(_, prior)| Arc::clone(prior));
        shared.push((options, record));
    }
    shared
}

impl PostgresFileFacts {
    pub(crate) fn embedded_mut(&mut self, index: usize) -> &mut EmbeddedSqlFileFacts {
        Arc::make_mut(&mut self.embedded_sql[index].1)
    }

    pub(crate) fn into_payload(self) -> FilePayload {
        std::sync::OnceLock::from(Box::new(self) as Box<dyn std::any::Any + Send + Sync>)
    }
}

static EMPTY: LazyLock<PostgresFileFacts> = LazyLock::new(PostgresFileFacts::default);

impl CheckFileFacts {
    pub(super) fn embedded_mut(&mut self, index: usize) -> &mut EmbeddedSqlFileFacts {
        self.postgres_mut().embedded_mut(index)
    }

    pub(crate) fn postgres_if_present(&self) -> Option<&PostgresFileFacts> {
        self.postgres_file
            .get()
            .map(|facts| facts.downcast_ref().expect("Postgres file fact payload"))
    }

    pub(crate) fn postgres(&self) -> &PostgresFileFacts {
        self.postgres_if_present().unwrap_or(&EMPTY)
    }

    // A policy may populate lazy caches, so it needs the file-owned payload.
    pub(crate) fn postgres_for_policy(&self) -> &PostgresFileFacts {
        self.postgres_file
            .get_or_init(|| Box::<PostgresFileFacts>::default())
            .downcast_ref()
            .expect("Postgres file fact payload")
    }

    pub(crate) fn postgres_and_source_prerequisites(
        &mut self,
    ) -> (&PostgresFileFacts, &mut SqlSourcePrerequisites) {
        let postgres = self.postgres_file.get().map_or(&*EMPTY, |facts| {
            facts.downcast_ref().expect("Postgres file fact payload")
        });
        (postgres, &mut self.sql_source_prerequisites)
    }

    pub(crate) fn postgres_if_present_mut(&mut self) -> Option<&mut PostgresFileFacts> {
        self.postgres_file
            .get_mut()
            .map(|facts| facts.downcast_mut().expect("Postgres file fact payload"))
    }

    pub(crate) fn postgres_mut(&mut self) -> &mut PostgresFileFacts {
        self.postgres_file
            .get_or_init(|| Box::<PostgresFileFacts>::default());
        self.postgres_file
            .get_mut()
            .unwrap()
            .downcast_mut()
            .expect("Postgres file fact payload")
    }
}

pub(crate) fn needs_import_support(file: &CheckFileFacts) -> bool {
    file.postgres_if_present().is_some_and(|file| {
        !file.sql_identifier_syntax.named_calls.is_empty()
            || file.embedded_sql.iter().any(|(_, facts)| {
                !facts.pending_imported.is_empty()
                    || !facts.imported_lock_helpers.is_empty()
                    || facts.pending_relative.needs_projection()
            })
    })
}

pub(crate) fn needs_importer_evidence(file: &CheckFileFacts) -> bool {
    use no_mistakes_postgres_engine::embedded::ImportKind;
    file.postgres_if_present().is_some_and(|file| {
        file.embedded_sql.iter().any(|(_, facts)| {
            facts.pending_relative.export_trust.is_some()
                || facts.pending_relative.imports.as_ref().is_some_and(|d| {
                    d.requests.iter().any(|r| match r.kind {
                        // Values another module could change at run time.
                        ImportKind::Filter
                        | ImportKind::Find
                        | ImportKind::Catalog
                        | ImportKind::Lookup
                        | ImportKind::Record => true,
                        // Static facts, immutable strings, and a kind that is
                        // never requested.
                        ImportKind::Type
                        | ImportKind::Query
                        | ImportKind::Const
                        | ImportKind::Key => false,
                    })
                })
        })
    })
}

pub(crate) fn literal_import_specifiers(
    file: &CheckFileFacts,
    follow_reexports: bool,
) -> Vec<String> {
    let Some(postgres) = file.postgres_if_present() else {
        return Vec::new();
    };
    let mut specifiers = Vec::new();
    for (_, facts) in &postgres.embedded_sql {
        if let Some(demand) = &facts.pending_relative.imports {
            specifiers.extend(demand.requests.iter().map(|r| r.specifier.clone()));
        }
    }
    if follow_reexports {
        if let Some(evidence) = &postgres.importer_evidence {
            specifiers.extend(evidence.literals.follow_specifiers());
        }
    }
    specifiers.sort();
    specifiers.dedup();
    specifiers
}

fn lock_syntax(
    embedded: &[(EmbeddedSqlOptions, EmbeddedSqlFileFacts)],
    source: &str,
    program: &oxc_ast::ast::Program<'_>,
) -> Option<LockReasonSyntax> {
    embedded
        .iter()
        .flat_map(|(_, file)| &file.postgres_rule_ids)
        .any(|id| {
            matches!(
                id.as_str(),
                "postgres-lock-reason" | "postgres-lock-ordering" | "postgres-conflict-ordering"
            )
        })
        .then(|| LockReasonSyntax::collect(source, program))
}
#[cfg(any(test, feature = "test-support"))]
mod test_support;
