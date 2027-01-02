use super::super::{
    query_annotation, sql_identifier_syntax, EmbeddedSqlFileFacts, EmbeddedSqlOptions,
};
use crate::CheckFileFactsPostgresExt as _;
use no_mistakes_core::codebase::check_facts::{
    CheckFactPlan, CheckFileFacts, SqlSourcePrerequisites,
};
use no_mistakes_core::codebase::postgres_analysis::FilePayload;
use query_annotation::QueryAnnotationFileFacts;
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
pub struct PostgresFileFacts {
    pub(crate) caller_alias: super::caller_alias::Evidence,
    pub(crate) ratchet_profiles: std::collections::BTreeMap<Arc<EmbeddedSqlOptions>, (bool, bool)>,
    pub(crate) ratchet_calls: super::super::ratchet::CallFingerprints,
    pub embedded_sql: Vec<(Arc<EmbeddedSqlOptions>, Arc<EmbeddedSqlFileFacts>)>,
    pub query_annotation: Vec<(EmbeddedSqlOptions, QueryAnnotationFileFacts)>,
    pub query_annotation_heads: Option<Arc<query_annotation::heads::AnnotationHeads>>,
    pub lock_reason_syntax: Option<LockReasonSyntax>,
    pub sql_identifier_syntax: sql_identifier_syntax::FileFacts,
    pub raw_sql_literals: Vec<(
        Vec<no_mistakes_postgres_engine::sql_statement_policy::RawSqlExemptCall>,
        Vec<super::super::raw_sql_literals::RawSqlLiteralSite>,
    )>,
    /// `None` when the module's program was not read for it.
    pub(crate) importer_evidence: Option<importer_evidence::Evidence>,
}
/// Compare the full facts, including helpers and span policy. Distinct keys
/// can share a record, but each must keep its exact configured profile.
fn share_profiles(
    plan: &CheckFactPlan,
    profiles: Vec<(EmbeddedSqlOptions, EmbeddedSqlFileFacts)>,
) -> Vec<(Arc<EmbeddedSqlOptions>, Arc<EmbeddedSqlFileFacts>)> {
    let mut shared: Vec<(Arc<_>, Arc<_>)> = Vec::with_capacity(profiles.len());
    for (options, mut facts) in profiles {
        facts.release_collect_state();
        let record = shared
            .iter()
            .find(|(_, prior)| **prior == facts)
            .map_or_else(|| Arc::new(facts), |(_, prior)| Arc::clone(prior));
        let entry = plan.embedded_sql_rule_ids.get_key_value(&options);
        let key = entry.map_or_else(|| Arc::new(options), |(key, _)| Arc::clone(key));
        shared.push((key, record));
    }
    shared
}
impl PostgresFileFacts {
    pub(crate) fn embedded_mut(&mut self, index: usize) -> &mut EmbeddedSqlFileFacts {
        Arc::make_mut(&mut self.embedded_sql[index].1)
    }
    pub fn into_payload(self) -> FilePayload {
        std::sync::OnceLock::from(Box::new(self) as Box<dyn std::any::Any + Send + Sync>)
    }
}
static EMPTY: LazyLock<PostgresFileFacts> = LazyLock::new(PostgresFileFacts::default);
pub(super) fn file_embedded_mut(
    file: &mut CheckFileFacts,
    index: usize,
) -> &mut EmbeddedSqlFileFacts {
    file_postgres_mut(file).embedded_mut(index)
}
pub(super) fn file_postgres_if_present(file: &CheckFileFacts) -> Option<&PostgresFileFacts> {
    file.postgres_file
        .get()
        .map(|facts| facts.downcast_ref().expect("Postgres file fact payload"))
}

pub(super) fn file_postgres(file: &CheckFileFacts) -> &PostgresFileFacts {
    file_postgres_if_present(file).unwrap_or(&EMPTY)
}

// A policy may populate lazy caches, so it needs the file-owned payload.
pub(super) fn file_postgres_for_policy(file: &CheckFileFacts) -> &PostgresFileFacts {
    file.postgres_file
        .get_or_init(|| Box::<PostgresFileFacts>::default())
        .downcast_ref()
        .expect("Postgres file fact payload")
}

pub(super) fn file_postgres_and_source_prerequisites(
    file: &mut CheckFileFacts,
) -> (&PostgresFileFacts, &mut SqlSourcePrerequisites) {
    let postgres = file.postgres_file.get().map_or(&*EMPTY, |facts| {
        facts.downcast_ref().expect("Postgres file fact payload")
    });
    (postgres, &mut file.sql_source_prerequisites)
}
pub(super) fn file_postgres_if_present_mut(
    file: &mut CheckFileFacts,
) -> Option<&mut PostgresFileFacts> {
    file.postgres_file
        .get_mut()
        .map(|facts| facts.downcast_mut().expect("Postgres file fact payload"))
}
pub(super) fn file_postgres_mut(file: &mut CheckFileFacts) -> &mut PostgresFileFacts {
    file.postgres_file
        .get_or_init(|| Box::<PostgresFileFacts>::default());
    file.postgres_file
        .get_mut()
        .unwrap()
        .downcast_mut()
        .expect("Postgres file fact payload")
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
                "postgres-lock-reason"
                    | "postgres-lock-ordering"
                    | "postgres-conflict-ordering"
                    | "postgres-lock-written-rows-only"
            )
        })
        .then(|| LockReasonSyntax::collect(source, program))
}
#[cfg(test)]
mod extracted_facts_tests;
#[cfg(any(test, feature = "test-support"))]
#[doc(hidden)]
pub mod test_support;
