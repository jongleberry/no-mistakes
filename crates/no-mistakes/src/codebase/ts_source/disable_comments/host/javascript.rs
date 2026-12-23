use super::{judge, HostDirective, Region};
use oxc_ast::ast::{JSXText, Program};
use oxc_ast_visit::Visit;
use std::ops::Range;

/// Comments of an already parsed program. JSX text is not a comment, but a
/// directive written there has always worked, so it stays usable.
pub(crate) fn directives(source: &str, program: &Program<'_>) -> Vec<HostDirective> {
    let mut regions: Vec<_> = program
        .comments
        .iter()
        .map(|comment| {
            Region::Comment(comment.span.start as usize..comment.span.end as usize)
        })
        .collect();
    let mut text = Text(Vec::new());
    text.visit_program(program);
    regions.extend(text.0.into_iter().map(|range| Region::Text {
        range,
        audited: true,
        quotes: false,
    }));
    regions.sort_by_key(|region| {
        let (Region::Comment(range) | Region::Text { range, .. }) = region;
        range.start
    });
    judge(source, regions, true)
}

struct Text(Vec<Range<usize>>);

impl<'a> Visit<'a> for Text {
    fn visit_jsx_text(&mut self, text: &JSXText<'a>) {
        self.0.push(text.span.start as usize..text.span.end as usize);
    }
}
