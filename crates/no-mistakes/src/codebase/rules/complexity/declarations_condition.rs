// Walk only the guards of unnamed classes. Retain literal contents and AST
// boundaries, but omit comments and whitespace between the tokens.
use oxc_ast::{
    ast::{Comment, Expression},
    AstKind,
};
use oxc_ast_visit::Visit;
use oxc_span::GetSpan;

pub(super) fn key(expr: &Expression<'_>, source: &str, comments: &[Comment]) -> String {
    let start = expr.span().start;
    let mut writer = Condition {
        source,
        offset: start,
        comments: &comments[comments.partition_point(|c| c.span.end <= start)..],
        text: String::new(),
    };
    writer.visit_expression(expr);
    writer.text
}

struct Condition<'s> {
    source: &'s str,
    offset: u32,
    comments: &'s [Comment],
    text: String,
}

impl Condition<'_> {
    fn through(&mut self, end: u32) {
        if self.offset >= end {
            return;
        }
        while let Some((comment, rest)) = self.comments.split_first() {
            if comment.span.start >= end {
                break;
            }
            self.token(comment.span.start);
            self.offset = self.offset.max(comment.span.end);
            self.comments = rest;
        }
        self.token(end);
    }

    fn token(&mut self, end: u32) {
        if self.offset < end {
            let raw = &self.source[self.offset as usize..end as usize];
            self.text.extend(raw.split_whitespace());
            self.offset = end;
        }
    }
}

impl<'a> Visit<'a> for Condition<'_> {
    fn enter_node(&mut self, node: AstKind<'a>) {
        let span = node.span();
        self.through(span.start);
        self.text.push('(');
        if matches!(
            node,
            AstKind::StringLiteral(_)
                | AstKind::RegExpLiteral(_)
                | AstKind::TemplateElement(_)
                | AstKind::JSXText(_)
        ) {
            self.text.push_str(span.source_text(self.source));
            self.offset = span.end;
        }
    }

    fn leave_node(&mut self, node: AstKind<'a>) {
        self.through(node.span().end);
        self.text.push(')');
    }
}
