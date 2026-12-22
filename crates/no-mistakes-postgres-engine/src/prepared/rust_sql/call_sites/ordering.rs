use super::statements::stmt_bounds;
use crate::lock_reason::OrderingStatement;
use syn::{
    spanned::Spanned, visit::Visit, Block, Expr, ExprForLoop, ExprIf, ExprLoop, ExprMatch,
    ExprWhile, Stmt,
};

fn span_pair(node: &impl Spanned) -> (u32, u32) {
    let range = node.span().byte_range();
    (range.start as u32, range.end as u32)
}

fn block_pair(block: &Block) -> (u32, u32) {
    (
        block.brace_token.span.open().byte_range().start as u32,
        block.span().byte_range().end as u32,
    )
}

/// Statement and control-flow body ranges for ordering waiver binding.
/// Closure blocks are excluded so trailing comments after `});` bind to outer calls.
pub fn ordering_statements(file: &syn::File) -> Vec<OrderingStatement> {
    let mut collector = OrderingCollector::default();
    collector.visit_file(file);
    collector.ranges.sort_by_key(OrderingStatement::sort_key);
    collector.ranges.dedup();
    collector.ranges
}

#[derive(Default)]
struct OrderingCollector {
    ranges: Vec<OrderingStatement>,
}

impl OrderingCollector {
    fn push_body(&mut self, start: u32, end: u32, body: (u32, u32)) {
        self.ranges.push(OrderingStatement {
            start,
            end,
            body: Some(body),
            is_statement: false,
        });
    }
}

impl<'ast> Visit<'ast> for OrderingCollector {
    fn visit_stmt(&mut self, stmt: &'ast Stmt) {
        if let Some((start, end)) = stmt_bounds(stmt) {
            let body = match stmt {
                Stmt::Local(local) => local
                    .init
                    .as_ref()
                    .and_then(|init| init.diverge.as_ref())
                    .map(|(_, diverge)| span_pair(diverge)),
                _ => None,
            };
            self.ranges.push(OrderingStatement {
                start,
                end,
                body,
                is_statement: true,
            });
        }
        syn::visit::visit_stmt(self, stmt);
    }

    fn visit_expr_if(&mut self, expr: &'ast ExprIf) {
        let (start, end) = span_pair(expr);
        self.push_body(start, end, block_pair(&expr.then_branch));
        if let Some((else_tok, else_expr)) = &expr.else_branch {
            match &**else_expr {
                Expr::If(else_if) => self.ranges.push(OrderingStatement {
                    start: else_tok.span.byte_range().start as u32,
                    end: span_pair(else_if).1,
                    body: Some(block_pair(&else_if.then_branch)),
                    is_statement: true,
                }),
                Expr::Block(else_block) => {
                    let body = block_pair(&else_block.block);
                    self.push_body(body.0, body.1, body);
                }
                _ => {}
            }
        }
        syn::visit::visit_expr_if(self, expr);
    }

    fn visit_expr_while(&mut self, expr: &'ast ExprWhile) {
        let (start, end) = span_pair(expr);
        self.push_body(start, end, block_pair(&expr.body));
        syn::visit::visit_expr_while(self, expr);
    }

    fn visit_expr_for_loop(&mut self, expr: &'ast ExprForLoop) {
        let (start, end) = span_pair(expr);
        self.push_body(start, end, block_pair(&expr.body));
        syn::visit::visit_expr_for_loop(self, expr);
    }

    fn visit_expr_loop(&mut self, expr: &'ast ExprLoop) {
        let body = block_pair(&expr.body);
        self.push_body(body.0, body.1, body);
        syn::visit::visit_expr_loop(self, expr);
    }

    fn visit_expr_match(&mut self, expr: &'ast ExprMatch) {
        let (start, end) = span_pair(expr);
        let open = expr.brace_token.span.open().byte_range().start as u32;
        self.push_body(start, end, (open, end));
        for arm in &expr.arms {
            let arm_start = span_pair(arm).0;
            let arm_body_end = span_pair(&arm.body).1;
            let arm_end = arm
                .comma
                .as_ref()
                .map_or(arm_body_end, |c| c.span().byte_range().start as u32);
            let guard_body = matches!(arm.pat, syn::Pat::Guard(_)).then(|| {
                (
                    arm.fat_arrow_token.spans[0].byte_range().start as u32,
                    arm_body_end,
                )
            });
            self.ranges.push(OrderingStatement {
                start: arm_start,
                end: arm_end,
                body: guard_body,
                is_statement: true,
            });
            if let Expr::Block(arm_block) = &*arm.body {
                let body = block_pair(&arm_block.block);
                self.push_body(body.0, body.1, body);
            }
        }
        syn::visit::visit_expr_match(self, expr);
    }
}
