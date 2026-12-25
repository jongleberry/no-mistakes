//! What code names other files with, where `syn` leaves plain tokens: the body
//! and the arguments of a macro, and a file that does not parse.
use super::model::{Module, Spot};
pub(in super::super) use super::written_path::WrittenPath;
use proc_macro2::{TokenStream, TokenTree};
use std::path::PathBuf;

mod bindings;
mod calls;
mod rules;
mod scan;
pub(super) use bindings::rounds;
pub(in super::super) use bindings::{Bindings, Bound};
use calls::tokens;
pub(in super::super) use calls::{named_files, Call};
use rules::Miss;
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

/// A rule of a macro that the file defines.
#[derive(Clone, PartialEq)]
pub(in super::super) struct Within {
    pub(in super::super) name: String,
    /// The place of the macro in `Unexpanded::defined`.
    pub(in super::super) macro_at: usize,
    rule: usize,
}

/// A macro that the file defines.
pub(in super::super) struct Defined {
    pub(in super::super) name: String,
    /// `#[macro_export]`: other crates can call it.
    pub(in super::super) exported: bool,
    /// In the body of another macro, so any file can end up with it.
    pub(in super::super) nested: bool,
    /// The text of each matcher. Empty when the rules cannot be read.
    matchers: Vec<String>,
}

/// What a call does with one rule of a macro.
pub(in super::super) enum Taken {
    No,
    Bound(Bindings),
    /// It can take the rule, but with what cannot be told.
    Unsure,
}

/// A file that the compiler takes where this is expanded.
pub(in super::super) struct Written {
    /// The macro whose body holds it. A path there starts at the file with the
    /// call, not at this one.
    pub(in super::super) within: Option<Within>,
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
        let macro_at = self.defined.len();
        let rules = rules::rules(body.clone());
        let matchers = rules.iter().flatten();
        let matchers = matchers.map(|(matcher, _)| matcher.to_string());
        self.defined.push(Defined {
            name: name.clone(),
            exported,
            nested,
            matchers: matchers.collect(),
        });
        let bodies = rules.map(|rules| rules.into_iter().map(|(_, body)| body).collect());
        let bodies: Vec<_> = bodies.unwrap_or_else(|| vec![body]);
        for (rule, body) in bodies.into_iter().enumerate() {
            let name = name.clone();
            let within = Within {
                name,
                macro_at,
                rule,
            };
            self.scan(body, &Place::new(Some(within), Spot::default()));
        }
    }

    /// The matchers of a macro that this file defines.
    pub(in super::super) fn matchers(&self, macro_at: usize) -> Vec<Vec<TokenTree>> {
        let matchers = self.defined.get(macro_at).map(|one| one.matchers.iter());
        let matchers = matchers.into_iter().flatten();
        matchers.filter_map(|text| tokens(text)).collect()
    }

    /// What a call with these arguments does with the rule `within`. The first
    /// rule that fits is the one that is taken.
    pub(in super::super) fn taken(
        matchers: &[Vec<TokenTree>],
        within: &Within,
        call: &[TokenTree],
    ) -> Taken {
        let mut sure = true;
        for (at, matcher) in matchers.iter().enumerate() {
            match rules::fit(matcher, call) {
                Err(Miss::No) if at == within.rule => return Taken::No,
                Err(Miss::No) => {}
                Ok(bindings) if at == within.rule && sure => return Taken::Bound(bindings),
                Ok(_) if at != within.rule => return Taken::No,
                Err(Miss::Unsure) if at != within.rule => sure = false,
                _ => return Taken::Unsure,
            }
        }
        Taken::Unsure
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
