use syn::{spanned::Spanned, visit::Visit, Stmt};

/// Byte ranges of statements, sorted by start. The end is the statement's
/// terminating `;` when it has one, so a trailing comment is past the range.
pub fn statements(file: &syn::File) -> Vec<(u32, u32)> {
    let mut collector = Collector::default();
    collector.visit_file(file);
    collector.ranges.sort_by_key(|&(start, _)| start);
    collector.ranges
}

#[derive(Default)]
struct Collector {
    ranges: Vec<(u32, u32)>,
}

impl<'ast> Visit<'ast> for Collector {
    fn visit_stmt(&mut self, stmt: &'ast Stmt) {
        let semi = match stmt {
            Stmt::Local(local) => Some(&local.semi_token),
            Stmt::Expr(_, semi) => semi.as_ref(),
            Stmt::Macro(item) => item.semi_token.as_ref(),
            Stmt::Item(_) => None,
        };
        if !matches!(stmt, Stmt::Item(_)) {
            let range = stmt.span().byte_range();
            let end = semi.map_or(range.end, |semi| semi.spans[0].byte_range().start);
            self.ranges.push((range.start as u32, end as u32));
        }
        syn::visit::visit_stmt(self, stmt);
    }
}
