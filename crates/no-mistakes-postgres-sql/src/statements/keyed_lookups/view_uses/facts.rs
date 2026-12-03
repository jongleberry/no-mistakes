use super::{key, Audit};
use crate::erased_visit::VisitErased;
use crate::statement_facts::SqlViewUseFact;
use sqlparser::ast::Statement;

pub(crate) fn collect(statement: &Statement, out: &mut Vec<SqlViewUseFact>) {
    let mut audit = Audit::default();
    let _ = statement.visit_erased(&mut audit);
    out.extend(audit.candidates.into_iter().map(|candidate| {
        SqlViewUseFact {
            relation: candidate.relation,
            database_qualified_relation: candidate.database_qualified_relation,
            whole_row_on_id: (candidate.key_proof != key::KeyProof::None
                || !candidate.column_keys.is_empty()
                || !candidate.qualified_peer_keys.is_empty()
                || candidate
                    .natural_join_peers
                    .iter()
                    .any(|peer| peer.constrains_id))
                && (candidate.embedded
                    || !candidate.row_arguments.is_empty()
                    || !candidate.schema_qualified_embeddings.is_empty())
                && !candidate.other_use,
            qualified_embedding: candidate.embedded,
            correlated_bare_id: candidate.correlated_bare_id,
            proven_id: candidate.key_proof != key::KeyProof::None,
            column_keys: candidate.column_keys,
            qualified_peer_keys: candidate.qualified_peer_keys,
            column_aliases: candidate.column_aliases,
            unqualified_columns: candidate.unqualified_columns,
            unresolved_column_ownership: candidate.unresolved_column_ownership,
            schema_qualified_reads: candidate.schema_qualified_reads,
            schema_qualified_embeddings: candidate.schema_qualified_embeddings,
            row_arguments: candidate.row_arguments,
            bare_row_reads: candidate.bare_row_reads,
            using_row_reads: candidate.using_row_reads,
            correlated_columns: candidate.correlated_columns,
            values_sort_reads: candidate.values_sort_reads,
            natural_join_peers: candidate.natural_join_peers,
            line: candidate.line,
            column: candidate.column,
        }
    }));
}

#[cfg(test)]
mod tests;
