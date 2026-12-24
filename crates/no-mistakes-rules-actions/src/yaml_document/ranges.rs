use granit_parser::{Event, Parser, ScalarStyle};
use std::ops::Range;

/// A part of a YAML file that can hold a comment, in bytes.
pub enum SourceRange {
    Comment(Range<usize>),
    BlockScalar(Range<usize>),
}

impl SourceRange {
    fn start(&self) -> usize {
        let (Self::Comment(range) | Self::BlockScalar(range)) = self;
        range.start
    }
}

/// Every comment and every `|` or `>` scalar, in source order. `None` when the file
/// does not parse, such as a template.
pub fn comment_and_block_scalar_ranges(source: &str) -> Option<Vec<SourceRange>> {
    let options = granit_parser::options! { emit_comments: true };
    let mut found = Vec::new();
    for event in Parser::new_from_str_with_options(source, options) {
        let (event, span) = event.ok()?;
        match event {
            Event::Comment { .. } => found.push(SourceRange::Comment(span.byte_range()?)),
            Event::Scalar {
                style: ScalarStyle::Literal { .. } | ScalarStyle::Folded { .. },
                ..
            } => {
                found.push(SourceRange::BlockScalar(span.byte_range()?));
            }
            _ => {}
        }
    }
    found.sort_by_key(SourceRange::start);
    Some(found)
}
