use no_mistakes_rule_kernel::finding::RuleFinding;
use no_mistakes_rule_kernel::paths::relative_slash_path;
use std::path::Path;
use syn::parse::ParseStream;
use syn::punctuated::Punctuated;
use syn::spanned::Spanned;
use syn::visit::{self, Visit};
use syn::{Attribute, LitBool, Meta, Token};

pub const RULE_ID: &str = "rust-no-inline-allows";

pub(super) fn findings_from_parsed(
    path: &Path,
    root: &Path,
    parsed: &syn::File,
) -> Vec<RuleFinding> {
    let file = relative_slash_path(root, path);
    let mut visitor = AllowAttrVisitor::default();
    visitor.visit_file(parsed);
    visitor
        .findings
        .into_iter()
        .map(|finding| RuleFinding {
            causes: Vec::new(),
            rule: RULE_ID.to_string(),
            file: file.clone(),
            line: finding.line,
            message: format!(
                "inline #[allow({})] attribute - fix the warning or move test-only code to a sibling test module",
                finding.lints
            ),
            import: None,
            target: None,
            uncovered_lines: Vec::new(),
        })
        .collect()
}

#[derive(Default)]
struct AllowAttrVisitor {
    findings: Vec<AllowAttrFinding>,
}

struct AllowAttrFinding {
    line: usize,
    lints: String,
}

impl<'ast> Visit<'ast> for AllowAttrVisitor {
    fn visit_attribute(&mut self, attr: &'ast Attribute) {
        self.visit_attr_meta(&attr.meta, attr.span().start().line);
        visit::visit_attribute(self, attr);
    }
}

impl AllowAttrVisitor {
    fn visit_attr_meta(&mut self, meta: &Meta, line: usize) {
        if meta.path().is_ident("allow") {
            self.findings.push(AllowAttrFinding {
                line,
                lints: allow_lints(meta),
            });
            return;
        }
        let Meta::List(list) = meta else { return };
        if !list.path.is_ident("cfg_attr") {
            return;
        }
        let Ok(attrs) = list.parse_args_with(parse_cfg_attributes) else {
            return;
        };
        for attr in attrs {
            self.visit_attr_meta(&attr, line);
        }
    }
}

fn parse_cfg_attributes(input: ParseStream) -> syn::Result<Punctuated<Meta, Token![,]>> {
    // Bare boolean cfg predicates parse as literals.
    if input.peek(LitBool) {
        let _: LitBool = input.parse()?;
    } else {
        let _: Meta = input.parse()?;
    }
    input.parse::<Token![,]>()?;
    Punctuated::parse_terminated(input)
}

fn allow_lints(meta: &Meta) -> String {
    match meta {
        Meta::List(list) => list
            .tokens
            .to_string()
            .chars()
            .filter(|c| !c.is_whitespace())
            .collect(),
        _ => String::new(),
    }
}
