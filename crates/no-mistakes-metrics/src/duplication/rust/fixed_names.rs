use std::collections::BTreeSet;
use syn::visit::{self, Visit};
use syn::{ExprField, ExprMethodCall, FieldPat, FieldValue, File, Member};

pub(super) const RUST_KEYWORDS: &[&str] = &[
    "as", "async", "await", "break", "const", "continue", "crate", "dyn", "else", "enum", "extern",
    "fn", "for", "if", "impl", "in", "let", "loop", "match", "mod", "move", "mut", "pub", "ref",
    "return", "self", "Self", "static", "struct", "super", "trait", "type", "unsafe", "use",
    "where", "while",
];

pub(super) fn is_rust_multi_punct(text: &str) -> bool {
    matches!(
        text,
        "::" | "->"
            | "=>"
            | ".."
            | "..="
            | "=="
            | "!="
            | "<="
            | ">="
            | "&&"
            | "||"
            | "<<"
            | ">>"
            | "+="
            | "-="
            | "*="
            | "/="
            | "%="
            | "&="
            | "|="
            | "^="
            | "<<="
            | ">>="
    )
}

pub(super) fn collect_fixed_names(ast: &File, offset: usize) -> BTreeSet<u32> {
    let mut visitor = RustFixedNames {
        offset,
        starts: BTreeSet::new(),
    };
    visitor.visit_file(ast);
    visitor.starts
}

struct RustFixedNames {
    offset: usize,
    starts: BTreeSet<u32>,
}

impl RustFixedNames {
    fn record_member(&mut self, member: &Member) {
        if let Member::Named(ident) = member {
            self.starts
                .insert((self.offset + ident.span().byte_range().start) as u32);
        }
    }
}

impl<'ast> Visit<'ast> for RustFixedNames {
    fn visit_expr_field(&mut self, node: &'ast ExprField) {
        self.record_member(&node.member);
        visit::visit_expr_field(self, node);
    }

    fn visit_expr_method_call(&mut self, node: &'ast ExprMethodCall) {
        self.starts
            .insert((self.offset + node.method.span().byte_range().start) as u32);
        visit::visit_expr_method_call(self, node);
    }

    fn visit_field_value(&mut self, node: &'ast FieldValue) {
        self.record_member(&node.member);
        visit::visit_field_value(self, node);
    }

    fn visit_field_pat(&mut self, node: &'ast FieldPat) {
        self.record_member(&node.member);
        visit::visit_field_pat(self, node);
    }
}
