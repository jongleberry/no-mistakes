//! The calls of macros that are not from the standard library.
use super::super::model::Spot;
use super::bindings::{transcripts, Bindings};
use super::scan::Place;
use super::Within;
use proc_macro2::{TokenStream, TokenTree};

pub(in super::super::super) struct Call {
    pub(in super::super::super) name: String,
    pub(in super::super::super) within: Option<Within>,
    pub(in super::super::super) spot: Spot,
    pub(in super::super::super) line: usize,
    /// The strings in the call that name a Rust file.
    pub(in super::super::super) files: Vec<String>,
    /// Whether it hands on an argument of the macro around it.
    pub(in super::super::super) forwards: bool,
    /// `None` when it is too long to name a file to include.
    text: Option<String>,
}

const MAX_CALL_TEXT: usize = 4096;

impl Call {
    pub(super) fn new(name: String, place: &Place, line: usize, tokens: TokenStream) -> Self {
        let mut call = Self {
            name,
            within: place.within.clone(),
            spot: place.spot.clone(),
            line,
            files: Vec::new(),
            forwards: false,
            text: None,
        };
        call.text = Some(tokens.to_string()).filter(|text| text.len() <= MAX_CALL_TEXT);
        call.forwards = named_files(tokens, &mut call.files);
        call
    }

    /// The arguments as written, in tokens.
    pub(in super::super::super) fn tokens(&self) -> Option<Vec<TokenTree>> {
        tokens(self.text.as_deref()?)
    }

    /// The arguments with what the macro around the call got, once for each time
    /// that the call is repeated. `None` when that cannot be told.
    pub(in super::super::super) fn arguments(&self, all: &Bindings) -> Option<Vec<Vec<TokenTree>>> {
        transcripts(&self.tokens()?, all)
    }
}

pub(super) fn tokens(text: &str) -> Option<Vec<TokenTree>> {
    let tokens: TokenStream = text.parse().ok()?;
    Some(tokens.into_iter().collect())
}

/// Adds the strings that name a Rust file. Whether there is a `$` too.
pub(in super::super::super) fn named_files(tokens: TokenStream, files: &mut Vec<String>) -> bool {
    let mut forwards = false;
    for token in tokens {
        match token {
            TokenTree::Group(group) => forwards |= named_files(group.stream(), files),
            TokenTree::Literal(literal) => match syn::Lit::new(literal) {
                syn::Lit::Str(text) if text.value().ends_with(".rs") => files.push(text.value()),
                _ => {}
            },
            TokenTree::Punct(mark) => forwards |= mark.as_char() == '$',
            TokenTree::Ident(_) => {}
        }
    }
    forwards
}
