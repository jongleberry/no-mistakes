use super::{Positions, ReasonStatus, VariantContext};

impl VariantContext<'_> {
    pub(super) fn variant_offset(
        &self,
        positions: &Positions<'_>,
        line: usize,
        column: usize,
    ) -> Option<usize> {
        self.variant_offsets?
            .get(positions.byte_offset(line, column)?)
            .filter(|offset| *offset != 0)
            .map(|offset| offset as usize)
    }
}

pub(super) fn merge_local_ts_reason(
    status: ReasonStatus,
    is_local: bool,
    source_line: usize,
    source_offset: Option<u32>,
    check: &VariantContext<'_>,
) -> ReasonStatus {
    if is_local {
        if let Some(comments) = check.ts_index {
            if let Some(offset) = source_offset {
                return status.merge(comments.status_for_ts_offset(source_line, offset));
            }
            if source_line != check.call_line {
                return status.merge(comments.status_for_ts_line(source_line));
            }
        }
    }
    status
}
