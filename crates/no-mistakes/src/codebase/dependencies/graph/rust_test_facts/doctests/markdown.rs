use macro_docs::tokens_have_doc;
use pulldown_cmark::{CodeBlockKind, Event, Parser, Tag};
use syn::visit::{self, Visit};
use syn::{Attribute, Expr, Lit, LitStr, Meta, Token};

mod macro_docs;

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

    fn visit_macro(&mut self, mac: &'ast syn::Macro) {
        if tokens_have_doc(&mac.tokens) {
            self.runnable = true;
        }
        visit::visit_macro(self, mac);
    }

    fn visit_ident(&mut self, _: &'ast syn::Ident) {
        self.finish();
    }

    fn visit_attribute(&mut self, attr: &'ast Attribute) {
        self.record(&attr.meta);
    }
}

impl Documentation {
    fn record(&mut self, meta: &Meta) {
        let meta = match meta {
            Meta::List(list) if list.path.is_ident("cfg_attr") => {
                if let Ok(attributes) = list.parse_args_with(conditional_docs) {
                    for attr in attributes {
                        self.record(&attr);
                    }
                }
                return;
            }
            Meta::NameValue(meta) if meta.path.is_ident("doc") => meta,
            _ => return,
        };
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

fn conditional_docs(
    input: syn::parse::ParseStream<'_>,
) -> syn::Result<syn::punctuated::Punctuated<Meta, Token![,]>> {
    let condition = input.parse::<Expr>()?;
    input.parse::<Token![,]>()?;
    let attrs = input.parse_terminated(|item| item.parse::<Meta>(), Token![,])?;
    Ok(if doctest_cfg(&condition) == Some(false) {
        Default::default()
    } else {
        attrs
    })
}

// rustdoc extracts examples with doc and doctest set, before the test harness
// is compiled. Platform, feature and user cfgs remain unknown.
fn doctest_cfg(expr: &Expr) -> Option<bool> {
    match expr {
        Expr::Path(p) if p.path.is_ident("doctest") || p.path.is_ident("doc") => Some(true),
        Expr::Path(p) if p.path.is_ident("test") => Some(false),
        Expr::Lit(syn::ExprLit {
            lit: Lit::Bool(value),
            ..
        }) => Some(value.value),
        Expr::Call(call) => {
            let Expr::Path(op) = call.func.as_ref() else {
                return None;
            };
            if op.path.is_ident("not") {
                return doctest_cfg(call.args.first()?).map(|value| !value);
            }
            let all = op.path.is_ident("all");
            if !all && !op.path.is_ident("any") {
                return None;
            }
            let mut result = Some(all);
            for arg in &call.args {
                match doctest_cfg(arg) {
                    Some(value) if value != all => return Some(value),
                    None => result = None,
                    _ => {}
                }
            }
            result
        }
        _ => None,
    }
}

fn rustdoc_word(word: &str) -> bool {
    matches!(
        word,
        "rust"
            | "no_run"
            | "compile_fail"
            | "should_panic"
            | "test_harness"
            | "edition2015"
            | "edition2018"
            | "edition2021"
            | "edition2024"
            | "standalone_crate"
    ) || (word.len() == 5 && word.starts_with('E') && word[1..].bytes().all(|c| c.is_ascii_digit()))
        || word
            .strip_prefix("ignore-")
            .is_some_and(|target| !target.is_empty())
}

fn fence_runnable(info: &str) -> bool {
    let words: Vec<_> = info
        .split(|c: char| c == ',' || c.is_whitespace())
        .filter(|word| !word.is_empty())
        .collect();
    if words.is_empty() {
        return true;
    }
    if words.contains(&"ignore") {
        return false;
    }
    let explicit_rust = words.contains(&"rust");
    words.iter().all(|word| rustdoc_word(word) || explicit_rust)
}

pub(super) fn runnable(text: &str) -> bool {
    Parser::new(text).any(|event| match event {
        Event::Start(Tag::CodeBlock(CodeBlockKind::Indented)) => true,
        Event::Start(Tag::CodeBlock(CodeBlockKind::Fenced(info))) => fence_runnable(&info),
        _ => false,
    })
}
