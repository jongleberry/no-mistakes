//! Whole lines with no independent execution, collected on the shared AST.
use oxc_ast::ast::{
    BindingPattern, Declaration, ExportDefaultDeclarationKind, Expression, Function, Program,
    Statement, TemplateLiteral,
};
use oxc_ast_visit::{walk, Visit};
use std::collections::BTreeSet;

pub(super) fn collect(program: &Program<'_>, source: &str) -> BTreeSet<u32> {
    // LCOV coordinates are ambiguous with non-LF line terminators or lossy decoding.
    if source.contains(['\u{2028}', '\u{2029}', '\u{fffd}'])
        || source
            .split_inclusive('\r')
            .skip(1)
            .any(|s| !s.starts_with('\n'))
    {
        return BTreeSet::new();
    }
    let mut visitor = Structural {
        source,
        starts: std::iter::once(0)
            .chain(source.match_indices('\n').map(|(i, _)| i + 1))
            .collect(),
        lines: BTreeSet::new(),
    };
    visitor.visit_program(program);
    visitor.lines
}

struct Structural<'s> {
    source: &'s str,
    starts: Vec<usize>,
    lines: BTreeSet<u32>,
}

impl Structural<'_> {
    fn header(&mut self, start: u32, function: &Function<'_>) {
        let Some(body) = &function.body else { return };
        // Defaults, decorators and destructuring can execute independently.
        if function.params.items.iter().any(|p| {
            p.initializer.is_some()
                || !p.decorators.is_empty()
                || !matches!(p.pattern, BindingPattern::BindingIdentifier(_))
        }) || function.params.rest.as_ref().is_some_and(|p| {
            !p.decorators.is_empty()
                || !matches!(p.rest.argument, BindingPattern::BindingIdentifier(_))
        }) {
            return;
        }
        self.mark(start as usize, body.span.start as usize + 1, false);
    }

    fn mark(&mut self, start: usize, end: usize, template: bool) {
        let first = self.starts.partition_point(|&s| s <= start) - 1;
        for i in first..self.starts.len() {
            let left = self.starts[i];
            if left >= end {
                break;
            }
            let right = self.starts.get(i + 1).copied().unwrap_or(self.source.len());
            if i == first && (template || !self.source[left..start].trim().is_empty()) {
                continue;
            }
            if end < right {
                let tail = self.source[end..right].trim();
                if !(tail.is_empty() || template && tail == ";") {
                    continue;
                }
            }
            self.lines.insert(i as u32 + 1);
        }
    }
}

impl<'a> Visit<'a> for Structural<'_> {
    fn visit_statement(&mut self, stmt: &Statement<'a>) {
        match stmt {
            Statement::FunctionDeclaration(f) => self.header(f.span.start, f),
            Statement::ExportDeclaration(export) => {
                if let Declaration::FunctionDeclaration(f) = &export.declaration {
                    self.header(export.span.start, f);
                }
            }
            Statement::ExportDefaultDeclaration(export) => {
                if let ExportDefaultDeclarationKind::FunctionDeclaration(f) = &export.declaration {
                    self.header(export.span.start, f);
                }
            }
            _ => {}
        }
        walk::walk_statement(self, stmt);
    }

    fn visit_template_literal(&mut self, template: &TemplateLiteral<'a>) {
        // Keep the opening expression. If an interpolation may execute
        // independently, only the final static tail can prove whole lines.
        if template
            .expressions
            .iter()
            .all(|e| matches!(e, Expression::Identifier(_)))
        {
            self.mark(
                template.span.start as usize,
                template.span.end as usize,
                true,
            );
        } else if let Some(tail) = template.quasis.last() {
            self.mark(tail.span.start as usize, template.span.end as usize, true);
        }
        walk::walk_template_literal(self, template);
    }
}
