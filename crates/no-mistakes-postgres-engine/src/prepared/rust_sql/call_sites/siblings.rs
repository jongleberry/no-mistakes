use proc_macro2::Span;
use syn::{
    spanned::Spanned, visit::Visit, ExprArray, ExprCall, ExprIf, ExprMatch, ExprMethodCall,
    ExprStruct, ExprTuple,
};

/// A sibling expression that is not a statement, as `(start, end, tight)` in
/// bytes. `tight` is true when the next sibling starts on the line `end` is on.
pub type Sibling = (u32, u32, bool);

/// Every sibling except the last in a group of expressions that share a
/// statement: match arms, `if`/`else` branches, tuple and array elements,
/// call and method-call arguments (closures included) and struct fields.
/// A lock's comment window ends at its own sibling, so a reason written for a
/// later sibling never covers an earlier one. Sorted by start. Macro bodies
/// are not parsed, so their arguments hold no siblings.
pub fn siblings(file: &syn::File) -> Vec<Sibling> {
    let mut collector = Collector::default();
    collector.visit_file(file);
    collector.found.sort_by_key(|&(start, ..)| start);
    collector.found
}

#[derive(Default)]
struct Collector {
    found: Vec<Sibling>,
}

/// Byte range and the lines it starts and ends on.
type Extent = (u32, u32, usize, usize);

fn extent(first: Span, last: Span) -> Extent {
    (
        first.byte_range().start as u32,
        last.byte_range().end as u32,
        first.start().line,
        last.end().line,
    )
}

fn of(node: &impl Spanned) -> Extent {
    let span = node.span();
    extent(span, span)
}

impl Collector {
    fn group(&mut self, items: Vec<Extent>) {
        for pair in items.windows(2) {
            let ((start, end, _, end_line), (.., next_line, _)) = (pair[0], pair[1]);
            self.found.push((start, end, next_line == end_line));
        }
    }
}

impl<'ast> Visit<'ast> for Collector {
    fn visit_expr_match(&mut self, expr: &'ast ExprMatch) {
        let arms = expr.arms.iter();
        self.group(
            arms.map(|arm| extent(arm.pat.span(), arm.body.span()))
                .collect(),
        );
        syn::visit::visit_expr_match(self, expr);
    }

    fn visit_expr_if(&mut self, expr: &'ast ExprIf) {
        if let Some((_, other)) = &expr.else_branch {
            self.group(vec![of(&expr.then_branch), of(other)]);
        }
        syn::visit::visit_expr_if(self, expr);
    }

    fn visit_expr_tuple(&mut self, expr: &'ast ExprTuple) {
        self.group(expr.elems.iter().map(of).collect());
        syn::visit::visit_expr_tuple(self, expr);
    }

    fn visit_expr_array(&mut self, expr: &'ast ExprArray) {
        self.group(expr.elems.iter().map(of).collect());
        syn::visit::visit_expr_array(self, expr);
    }

    fn visit_expr_call(&mut self, expr: &'ast ExprCall) {
        self.group(expr.args.iter().map(of).collect());
        syn::visit::visit_expr_call(self, expr);
    }

    fn visit_expr_method_call(&mut self, expr: &'ast ExprMethodCall) {
        self.group(expr.args.iter().map(of).collect());
        syn::visit::visit_expr_method_call(self, expr);
    }

    fn visit_expr_struct(&mut self, expr: &'ast ExprStruct) {
        self.group(expr.fields.iter().map(of).collect());
        syn::visit::visit_expr_struct(self, expr);
    }
}
