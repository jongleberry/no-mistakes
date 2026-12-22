use crate::prepared::rust_sql::macros;
use proc_macro2::Span;
use syn::{
    punctuated::Punctuated, spanned::Spanned, visit::Visit, ExprArray, ExprCall, ExprIf, ExprMatch,
    ExprMethodCall, ExprStruct, ExprTuple, Macro,
};

/// A sibling expression that is not a statement, in bytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Sibling {
    pub start: u32,
    /// Where a reason for this sibling stops. With `tight` this is its
    /// separator (the comma, or `else`), so a reason between the expression
    /// and the separator belongs to it. Otherwise it is the expression's end.
    pub end: u32,
    /// The next sibling starts on the line the separator is on, so a reason
    /// after the separator belongs to that next sibling.
    pub tight: bool,
    /// End of the group's last sibling: a lock in `end..reach` is in a later
    /// sibling of the same group.
    pub reach: u32,
}

/// Every sibling except the last in a group of expressions that share a
/// statement: match arms, `if`/`else` branches, tuple and array elements,
/// call and method-call arguments (closures included) and struct fields.
/// A lock's comment window ends at its own sibling when a later sibling holds
/// a lock, so a reason written for a later sibling never covers an earlier
/// one. Sorted by start. Macro inputs, `select!` arms included, are split by
/// `macros::inputs`, as the SQL collector splits them. A macro body it cannot
/// split has no siblings.
pub fn siblings(file: &syn::File) -> Vec<Sibling> {
    let mut collector = Collector::default();
    collector.visit_file(file);
    collector.found.sort_by_key(|sibling| sibling.start);
    collector.found
}

#[derive(Default)]
struct Collector {
    found: Vec<Sibling>,
}

/// An expression with the separator that follows it, if any.
struct Item {
    start: (u32, usize),
    end: (u32, usize),
    separator: Option<Span>,
}

fn item(first: Span, last: Span, separator: Option<Span>) -> Item {
    Item {
        start: (first.byte_range().start as u32, first.start().line),
        end: (last.byte_range().end as u32, last.end().line),
        separator,
    }
}

fn of(node: &impl Spanned, separator: Option<Span>) -> Item {
    let span = node.span();
    item(span, span, separator)
}

fn punctuated<T: Spanned, P: Spanned>(list: &Punctuated<T, P>) -> Vec<Item> {
    list.pairs()
        .map(|pair| of(*pair.value(), pair.punct().map(|punct| punct.span())))
        .collect()
}

impl Collector {
    fn group(&mut self, items: Vec<Item>) {
        let Some(last) = items.last() else { return };
        let reach = last.end.0;
        for pair in items.windows(2) {
            let (this, next) = (&pair[0], &pair[1]);
            let separator = this.separator.map(|span| span.byte_range());
            let line = this.separator.map_or(this.end.1, |span| span.end().line);
            let tight = next.start.1 == line;
            let end = match (&separator, tight) {
                (Some(range), true) => range.start as u32,
                _ => this.end.0,
            };
            self.found.push(Sibling {
                start: this.start.0,
                end,
                tight,
                reach,
            });
        }
    }
}

impl<'ast> Visit<'ast> for Collector {
    fn visit_expr_match(&mut self, expr: &'ast ExprMatch) {
        let arms = expr.arms.iter().map(|arm| {
            let comma = arm.comma.as_ref().map(|comma| comma.span());
            item(arm.pat.span(), arm.body.span(), comma)
        });
        self.group(arms.collect());
        syn::visit::visit_expr_match(self, expr);
    }

    fn visit_expr_if(&mut self, expr: &'ast ExprIf) {
        if let Some((_, other)) = &expr.else_branch {
            let separator = expr.else_branch.as_ref().map(|(token, _)| token.span());
            self.group(vec![of(&expr.then_branch, separator), of(other, None)]);
        }
        syn::visit::visit_expr_if(self, expr);
    }

    fn visit_expr_tuple(&mut self, expr: &'ast ExprTuple) {
        self.group(punctuated(&expr.elems));
        syn::visit::visit_expr_tuple(self, expr);
    }

    fn visit_expr_array(&mut self, expr: &'ast ExprArray) {
        self.group(punctuated(&expr.elems));
        syn::visit::visit_expr_array(self, expr);
    }

    fn visit_expr_call(&mut self, expr: &'ast ExprCall) {
        self.group(punctuated(&expr.args));
        syn::visit::visit_expr_call(self, expr);
    }

    fn visit_expr_method_call(&mut self, expr: &'ast ExprMethodCall) {
        self.group(punctuated(&expr.args));
        syn::visit::visit_expr_method_call(self, expr);
    }

    fn visit_macro(&mut self, invocation: &'ast Macro) {
        let Some(inputs) = macros::inputs(invocation) else {
            return;
        };
        let items = inputs
            .iter()
            .map(|input| item(input.first, input.last, input.separator));
        self.group(items.collect());
        for expr in inputs.iter().flat_map(|input| &input.exprs) {
            self.visit_expr(expr);
        }
    }

    fn visit_expr_struct(&mut self, expr: &'ast ExprStruct) {
        self.group(punctuated(&expr.fields));
        syn::visit::visit_expr_struct(self, expr);
    }
}
