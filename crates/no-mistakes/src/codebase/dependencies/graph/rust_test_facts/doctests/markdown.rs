use pulldown_cmark::{CodeBlockKind, Event, Parser, Tag};
use syn::visit::{self, Visit};
use syn::{Attribute, Expr, Lit, LitStr, Meta};

#[derive(Default)]
pub(crate) struct Documentation {
    pub(super) runnable: bool,
    pub(super) computed: bool,
    pub(super) includes: Vec<String>,
    text: String,
}

impl Documentation {
    pub(super) fn finish(&mut self) {
        if !self.text.is_empty() {
            self.runnable |= runnable(&self.text);
            self.text.clear();
        }
    }
}

// Keep consecutive doc attributes together, but never join fences across items.
impl<'ast> Visit<'ast> for Documentation {
    fn visit_item(&mut self, item: &'ast syn::Item) {
        self.finish();
        if !super::super::syntax::module_attributes::test_gated(item) {
            visit::visit_item(self, item);
        }
    }

    // Function bodies and initializers do not export documented items.
    fn visit_block(&mut self, _: &'ast syn::Block) {}

    fn visit_ident(&mut self, _: &'ast syn::Ident) {
        self.finish();
    }

    fn visit_attribute(&mut self, attr: &'ast Attribute) {
        let Meta::NameValue(meta) = &attr.meta else {
            return;
        };
        if !meta.path.is_ident("doc") {
            return;
        }
        match &meta.value {
            Expr::Lit(literal) => {
                if let Lit::Str(text) = &literal.lit {
                    let text = text.value();
                    self.text.push_str(text.strip_prefix(' ').unwrap_or(&text));
                    self.text.push('\n');
                }
            }
            Expr::Macro(call) if call.mac.path.is_ident("include_str") => {
                match call.mac.parse_body::<LitStr>() {
                    Ok(path) => self.includes.push(path.value()),
                    Err(_) => self.computed = true,
                }
            }
            _ => self.computed = true,
        }
    }
}

pub(super) fn runnable(text: &str) -> bool {
    Parser::new(text).any(|event| match event {
        Event::Start(Tag::CodeBlock(CodeBlockKind::Indented)) => true,
        Event::Start(Tag::CodeBlock(CodeBlockKind::Fenced(info))) => info
            .split(|c: char| c == ',' || c.is_whitespace())
            .all(|word| {
                matches!(
                    word,
                    "" | "rust"
                        | "no_run"
                        | "compile_fail"
                        | "should_panic"
                        | "edition2015"
                        | "edition2018"
                        | "edition2021"
                        | "edition2024"
                        | "standalone_crate"
                ) || (word.len() == 5
                    && word.starts_with('E')
                    && word[1..].bytes().all(|c| c.is_ascii_digit()))
            }),
        _ => false,
    })
}
