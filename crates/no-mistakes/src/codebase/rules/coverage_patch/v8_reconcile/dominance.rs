use std::collections::BTreeMap;

use oxc_ast::ast::Statement;

use super::expr::{classify_proof_step, ProofStep};

pub(super) fn has_dominated_positive_hit(
    following: &[Statement<'_>],
    decl_end: u32,
    shards: &[&BTreeMap<u32, u64>],
    line_starts: &[usize],
) -> bool {
    for stmt in following {
        match classify_proof_step(stmt, line_starts) {
            ProofStep::Skip => {}
            ProofStep::Continue((start, end)) => {
                let lo = start.max(decl_end + 1);
                if lo <= end
                    && shards
                        .iter()
                        .any(|lines| lines.range(lo..=end).any(|(_, &h)| h > 0))
                {
                    return true;
                }
            }
            ProofStep::BranchHeader(range) => {
                if let Some((start, end)) = range {
                    let lo = start.max(decl_end + 1);
                    if lo <= end
                        && shards
                            .iter()
                            .any(|lines| lines.range(lo..=end).any(|(_, &h)| h > 0))
                    {
                        return true;
                    }
                }
                break;
            }
        }
    }
    false
}
