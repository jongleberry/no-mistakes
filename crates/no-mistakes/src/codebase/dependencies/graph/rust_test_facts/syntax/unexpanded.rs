//! What code names other files with, where `syn` leaves plain tokens: the body
//! and the arguments of a macro, and a file that does not parse.
use super::model::{Module, Spot};
pub(in super::super) use super::written_path::WrittenPath;
use proc_macro2::{TokenStream, TokenTree};
use std::path::PathBuf;
use syn::ext::IdentExt;

mod scan;
use scan::Place;

/// A folder for the files of nested modules, and whether it starts beside the
/// file whatever that file's name is.
pub(super) type Directory = (PathBuf, bool);

#[derive(Default)]
pub(in super::super) struct Unexpanded {
    pub(in super::super) written: Vec<Written>,
    pub(in super::super) calls: Vec<Call>,
    pub(in super::super) defined: Vec<Defined>,
}

/// A macro that the file defines.
pub(in super::super) struct Defined {
    pub(in super::super) name: String,
    /// `#[macro_export]`: other crates can call it.
    pub(in super::super) exported: bool,
    /// In the body of another macro, so any file can end up with it.
    pub(in super::super) nested: bool,
}

/// A file that the compiler takes where this is expanded.
pub(in super::super) struct Written {
    /// The macro whose body holds it. A path there starts at the file with the
    /// call, not at this one.
    pub(in super::super) within: Option<String>,
    pub(in super::super) line: usize,
    /// Inside `quote!`: the code ends up in a file that is not known.
    pub(in super::super) quoted: bool,
    /// The module that it adds: none for an `include!`, and an empty name when
    /// the call gives it.
    pub(in super::super) child: Option<String>,
    /// Below the call, for the body of a macro.
    pub(in super::super) spot: Spot,
    pub(in super::super) target: Target,
}

pub(in super::super) enum Target {
    File(WrittenPath),
    Module(Module),
}

pub(in super::super) struct Call {
    pub(in super::super) name: String,
    pub(in super::super) within: Option<String>,
    pub(in super::super) spot: Spot,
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
        found.scan(source.parse().ok()?, &Place::new(None, Spot::default()));
        Some(found)
    }

    pub(super) fn macro_rules(&mut self, name: String, item: &syn::ItemMacro) {
        let mut attributes = item.attrs.iter();
        let exported = attributes.any(|one| match &one.meta {
            syn::Meta::Path(path) => path.is_ident("macro_export"),
            syn::Meta::List(list) => {
                list.path.is_ident("macro_export") || exports(list.tokens.clone())
            }
            syn::Meta::NameValue(_) => false,
        });
        self.definition(name, item.mac.tokens.clone(), exported, false);
    }

    fn definition(&mut self, name: String, body: TokenStream, exported: bool, nested: bool) {
        self.scan(body, &Place::new(Some(name.clone()), Spot::default()));
        self.defined.push(Defined {
            name,
            exported,
            nested,
        });
    }

    pub(super) fn module_file(&mut self, line: usize, module: Module, spot: Spot) {
        self.written.push(Written {
            within: None,
            line,
            quoted: false,
            child: Some(module.name.clone()),
            spot,
            target: Target::Module(module),
        });
    }

    pub(super) fn tokens(&mut self, tokens: TokenStream, spot: Spot) {
        self.scan(tokens, &Place::new(None, spot));
    }

    pub(super) fn macro_call(&mut self, call: &syn::Macro, spot: Spot) {
        if let Some(name) = call.path.segments.last() {
            self.record_call(&name.ident, call.tokens.clone(), &Place::new(None, spot));
        }
    }
}

/// Whether an attribute is `macro_export`, also behind a `cfg_attr`.
fn exports(attribute: TokenStream) -> bool {
    attribute.into_iter().any(|token| match token {
        TokenTree::Group(group) => exports(group.stream()),
        TokenTree::Ident(name) => name == "macro_export",
        _ => false,
    })
}

impl Call {
    fn new(name: String, place: &Place, line: usize, tokens: TokenStream) -> Self {
        let mut call = Self {
            name,
            within: place.within.clone(),
            spot: place.spot.clone(),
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

/// The folders for the modules inside an inline module, which is below its
/// name or a path that an attribute gives it.
pub(super) fn nested(
    around: &[Directory],
    name: Option<&str>,
    paths: &[PathBuf],
) -> Vec<Directory> {
    let mut found = Vec::new();
    for (directory, source_relative) in around {
        found.extend(name.map(|name| (directory.join(name), *source_relative)));
        let top = *directory == PathBuf::new();
        let paths = paths.iter();
        found.extend(paths.map(|path| (directory.join(path), *source_relative || top)));
    }
    found
}
