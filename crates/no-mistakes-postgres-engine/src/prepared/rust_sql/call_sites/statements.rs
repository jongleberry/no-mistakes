use syn::{spanned::Spanned, visit::Visit, Block, ExprMatch, Stmt};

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
        if let Some((start, end)) = stmt_bounds(stmt) {
            self.ranges.push((start, end));
        }
        syn::visit::visit_stmt(self, stmt);
    }
}

pub(super) fn stmt_bounds(stmt: &Stmt) -> Option<(u32, u32)> {
    let semi = match stmt {
        Stmt::Local(local) => Some(&local.semi_token),
        Stmt::Expr(_, semi) => semi.as_ref(),
        Stmt::Macro(item) => item.semi_token.as_ref(),
        Stmt::Item(_) => return None,
    };
    let range = stmt.span().byte_range();
    let end = semi.map_or(range.end, |semi| semi.spans[0].byte_range().start);
    Some((range.start as u32, end as u32))
}

/// Byte offsets of the `{` that opens each nested block (`if`, `match`,
/// `for`, `while`, `loop`, `let ... else`, closures and plain blocks), sorted.
/// A lock's comment window stops at the first one after the lock call.
pub fn block_opens(file: &syn::File) -> Vec<u32> {
    let mut collector = Blocks::default();
    collector.visit_file(file);
    collector.opens.sort_unstable();
    collector.opens
}

#[derive(Default)]
struct Blocks {
    opens: Vec<u32>,
}

impl<'ast> Visit<'ast> for Blocks {
    fn visit_block(&mut self, block: &'ast Block) {
        self.opens
            .push(block.brace_token.span.open().byte_range().start as u32);
        syn::visit::visit_block(self, block);
    }

    fn visit_expr_match(&mut self, expr: &'ast ExprMatch) {
        self.opens
            .push(expr.brace_token.span.open().byte_range().start as u32);
        syn::visit::visit_expr_match(self, expr);
    }
}
