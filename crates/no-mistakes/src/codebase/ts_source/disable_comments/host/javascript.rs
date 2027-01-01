use super::{judge, HostDirective, Region};
use oxc_ast::ast::{JSXText, Program};
use oxc_ast_visit::Visit;
use std::ops::Range;

/// Comments of an already parsed program. JSX text is not a comment, but a
/// directive written there has always worked, so it stays usable.
#[doc(hidden)]
pub fn directives(source: &str, program: &Program<'_>) -> Vec<HostDirective> {
    let mut regions: Vec<_> = comments(program).collect();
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

/// The same without JSX text, for a rule that numbers its lines by JavaScript's own
/// line breaks. `source` has the length of the parsed text.
#[doc(hidden)]
pub fn comment_directives(source: &str, program: &Program<'_>) -> Vec<HostDirective> {
    judge(source, comments(program).collect(), true)
}

fn comments<'a>(program: &'a Program<'_>) -> impl Iterator<Item = Region> + 'a {
    program
        .comments
        .iter()
        .map(|comment| Region::Comment(comment.span.start as usize..comment.span.end as usize))
}

struct Text(Vec<Range<usize>>);

impl<'a> Visit<'a> for Text {
    fn visit_jsx_text(&mut self, text: &JSXText<'a>) {
        self.0.push(text.span.start as usize..text.span.end as usize);
    }
}
