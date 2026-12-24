use super::Region;
use crate::codebase::yaml_document::{comment_and_block_scalar_ranges, SourceRange};

/// A block scalar usually holds a script, whose comments have always counted.
pub(super) fn regions(source: &str) -> Option<Vec<Region>> {
    let ranges = comment_and_block_scalar_ranges(source)?;
    Some(
        ranges
            .into_iter()
            .map(|range| match range {
                SourceRange::Comment(range) => Region::Comment(range),
                SourceRange::BlockScalar(range) => Region::Text {
                    range,
                    audited: true,
                    quotes: true,
                },
            })
            .collect(),
    )
}
