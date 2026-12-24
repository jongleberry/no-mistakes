//! What code names other files with, where `syn` leaves plain tokens: the body
//! and the arguments of a macro, and a file that does not parse.
use super::model::Module;
pub(in super::super) use super::written_path::WrittenPath;
use proc_macro2::{TokenStream, TokenTree};
use syn::ext::IdentExt;

mod scan;
use scan::Place;
pub(super) use scan::{nested, Directory};

#[derive(Default)]
pub(in super::super) struct Unexpanded {
    pub(in super::super) written: Vec<Written>,
    pub(in super::super) calls: Vec<Call>,
    /// The macros that the file defines.
    pub(in super::super) defined: Vec<String>,
}

/// A file that the compiler takes where this is expanded.
pub(in super::super) struct Written {
    /// The macro whose body holds it. A path there starts at the file with the
    /// call, not at this one.
    pub(in super::super) within: Option<String>,
    pub(in super::super) line: usize,
    /// Inside `quote!`: the code ends up in a file that is not known.
    pub(in super::super) quoted: bool,
    pub(in super::super) target: Target,
}

pub(in super::super) enum Target {
    File(WrittenPath),
    Module(Module),
}

pub(in super::super) struct Call {
    pub(in super::super) name: String,
    pub(in super::super) within: Option<String>,
    pub(in super::super) line: usize,
    /// The names and strings in the call.
    pub(in super::super) arguments: Vec<String>,
    /// Whether one of them is the whole of every argument.
    pub(in super::super) plain: bool,
    /// Whether it hands on an argument of the macro around it.
    pub(in super::super) forwards: bool,
}

/// More arguments than this do not name a file to include.
const MAX_ARGUMENTS: usize = 16;

impl Unexpanded {
    /// `None` when the text is not even Rust tokens.
    pub(in super::super) fn of_source(source: &str) -> Option<Self> {
        let mut found = Self::default();
        found.scan(source.parse().ok()?, &Place::new(None));
        Some(found)
    }

    pub(super) fn definition(&mut self, name: String, body: TokenStream) {
        self.scan(body, &Place::new(Some(name.clone())));
        self.defined.push(name);
    }

    pub(super) fn module_file(&mut self, line: usize, module: Module) {
        self.written.push(Written {
            within: None,
            line,
            quoted: false,
            target: Target::Module(module),
        });
    }

    pub(super) fn tokens(&mut self, tokens: TokenStream) {
        self.scan(tokens, &Place::new(None));
    }

    pub(super) fn macro_call(&mut self, call: &syn::Macro) {
        if let Some(name) = call.path.segments.last() {
            self.record_call(&name.ident, call.tokens.clone(), &Place::new(None));
        }
    }
}

impl Call {
    fn new(name: String, within: Option<String>, line: usize, tokens: TokenStream) -> Self {
        let mut call = Self {
            name,
            within,
            line,
            arguments: Vec::new(),
            plain: true,
            forwards: false,
        };
        call.read(tokens);
        if call.arguments.len() > MAX_ARGUMENTS {
            (call.arguments, call.plain) = (Vec::new(), false);
        }
        call
    }

    fn read(&mut self, tokens: TokenStream) {
        for token in tokens {
            if self.arguments.len() > MAX_ARGUMENTS {
                return;
            }
            match token {
                TokenTree::Group(group) => self.read(group.stream()),
                TokenTree::Ident(name) => self.arguments.push(name.unraw().to_string()),
                TokenTree::Literal(literal) => {
                    if let syn::Lit::Str(text) = syn::Lit::new(literal) {
                        self.arguments.push(text.value());
                    }
                }
                TokenTree::Punct(mark) => {
                    self.forwards |= mark.as_char() == '$';
                    self.plain &= !matches!(mark.as_char(), '$' | '!');
                }
            }
        }
    }
}
