use super::Scope;
use crate::statement_facts::{SqlBareViewRowRead, SqlBareViewRowScope};

pub(super) fn bare_read(scopes: &[Scope], index: usize, name: String) -> SqlBareViewRowRead {
    let scopes = scopes
        .iter()
        .rev()
        .map(|scope| {
            let mut level = SqlBareViewRowScope {
                view_input: false,
                known_peer_column: scope.known_columns.contains(&name),
                peers: Vec::new(),
                opaque_peer: scope.inputs > scope.known_inputs + scope.physical_inputs.len(),
            };
            for input in &scope.physical_inputs {
                if input.candidate == Some(index) {
                    level.view_input = true;
                } else if input.renamed {
                    level.opaque_peer = true;
                } else {
                    level.peers.push(input.relation.clone());
                }
            }
            level.peers.sort_unstable();
            level.peers.dedup();
            level
        })
        .collect();
    SqlBareViewRowRead { name, scopes }
}

pub(super) fn record_bare_row_read(
    candidate: &mut super::super::Candidate,
    read: SqlBareViewRowRead,
) {
    if read
        .scopes
        .iter()
        .any(|scope| scope.known_peer_column || scope.opaque_peer || !scope.peers.is_empty())
    {
        if !candidate.bare_row_reads.contains(&read) {
            candidate.bare_row_reads.push(read);
        }
    } else {
        candidate.other_use = true;
    }
}
