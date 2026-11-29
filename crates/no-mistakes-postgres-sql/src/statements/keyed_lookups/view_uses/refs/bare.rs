use super::Scope;
use crate::statement_facts::{SqlBareViewRowRead, SqlBareViewRowScope};

pub(super) fn bare_read(scopes: &[Scope], index: usize, name: String) -> SqlBareViewRowRead {
    read(scopes, index, name, false)
}

pub(super) fn joined_bare_read(scopes: &[Scope], index: usize, name: String) -> SqlBareViewRowRead {
    read(scopes, index, name, true)
}

fn read(scopes: &[Scope], index: usize, name: String, include_joins: bool) -> SqlBareViewRowRead {
    let scopes = scopes
        .iter()
        .rev()
        .map(|scope| {
            let mut level = SqlBareViewRowScope {
                view_input: false,
                known_peer_column: scope.known_columns.contains(&name),
                peers: Vec::new(),
                opaque_peer: false,
            };
            let joins = scope
                .join_outputs
                .iter()
                .filter(|(name, _)| include_joins && scope.bindings.contains_key(*name));
            level.opaque_peer = scope.inputs
                > scope.known_inputs + scope.physical_inputs.len() + joins.clone().count();
            for (_, output) in joins.clone() {
                level.known_peer_column |= output.known_columns.contains(&name);
                level.opaque_peer |= output.opaque_input;
            }
            let physical = scope
                .physical_inputs
                .iter()
                .chain(joins.flat_map(|(_, output)| &output.physical_inputs));
            for input in physical {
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
