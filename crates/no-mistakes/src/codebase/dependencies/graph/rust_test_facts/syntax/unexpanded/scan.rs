//! Walks plain tokens for the modules, `include!`s and calls they hold.
use super::super::written_path::{attribute_paths, WrittenPath};
use super::super::{macros::STANDARD, model::Module};
use super::{Call, Target, Unexpanded, Written};
use proc_macro2::{Delimiter, TokenStream, TokenTree};
use std::path::PathBuf;
use syn::ext::IdentExt;

/// A folder for the files of nested modules, and whether it starts beside the
/// file whatever that file's name is.
pub(in super::super) type Directory = (PathBuf, bool);

#[derive(Clone)]
pub(super) struct Place {
    within: Option<String>,
    /// Inside `quote!`: the code ends up in a file that is not known.
    quoted: bool,
    directories: Vec<Directory>,
}

impl Unexpanded {
    pub(super) fn scan(&mut self, tokens: TokenStream, place: &Place) {
        let tokens: Vec<_> = tokens.into_iter().collect();
        let mut rest = tokens.as_slice();
        let mut paths = Vec::new();
        while let Some(first) = rest.first() {
            rest = match rest {
                [TokenTree::Punct(hash), TokenTree::Group(attribute), rest @ ..]
                    if hash.as_char() == '#' && attribute.delimiter() == Delimiter::Bracket =>
                {
                    paths.extend(attribute_paths(attribute.stream()));
                    rest
                }
                [TokenTree::Ident(rules), TokenTree::Punct(bang), TokenTree::Ident(name), TokenTree::Group(body), rest @ ..]
                    if rules == "macro_rules" && bang.as_char() == '!' =>
                {
                    self.definition(name.unraw().to_string(), body.stream());
                    rest
                }
                [TokenTree::Ident(name), TokenTree::Punct(bang), TokenTree::Group(arguments), rest @ ..]
                    if bang.as_char() == '!' =>
                {
                    self.record_call(name, arguments.stream(), place);
                    rest
                }
                [TokenTree::Ident(keyword), TokenTree::Ident(name), TokenTree::Punct(end), rest @ ..]
                    if keyword == "mod" && end.as_char() == ';' =>
                {
                    let line = name.span().start().line;
                    self.module(&name.unraw().to_string(), line, &paths, place);
                    paths.clear();
                    rest
                }
                [TokenTree::Ident(keyword), TokenTree::Punct(_), TokenTree::Ident(name), TokenTree::Punct(end), rest @ ..]
                    if keyword == "mod" && end.as_char() == ';' =>
                {
                    // `mod $name;`: only a written path says which file it is.
                    let line = name.span().start().line;
                    for path in paths.drain(..) {
                        self.file(path, line, place);
                    }
                    rest
                }
                [TokenTree::Ident(keyword), TokenTree::Ident(name), TokenTree::Group(body), rest @ ..]
                    if keyword == "mod" && body.delimiter() == Delimiter::Brace =>
                {
                    let literal = paths
                        .iter()
                        .filter_map(WrittenPath::literal)
                        .collect::<Vec<_>>();
                    let inner = Place {
                        directories: nested(
                            &place.directories,
                            Some(&name.unraw().to_string()),
                            &literal,
                        ),
                        ..place.clone()
                    };
                    self.scan(body.stream(), &inner);
                    paths.clear();
                    rest
                }
                [_, rest @ ..] => {
                    if let TokenTree::Group(group) = first {
                        self.scan(group.stream(), place);
                    }
                    if matches!(first, TokenTree::Punct(end) if end.as_char() == ';') {
                        paths.clear();
                    }
                    rest
                }
                [] => rest,
            };
        }
    }

    fn file(&mut self, path: WrittenPath, line: usize, place: &Place) {
        let path = if place.quoted || !place.top() {
            path.below_unknown()
        } else {
            path
        };
        self.push(line, place, Target::File(path));
    }

    fn push(&mut self, line: usize, place: &Place, target: Target) {
        self.written.push(Written {
            within: place.within.clone(),
            line,
            target,
        });
    }

    fn module(&mut self, name: &str, line: usize, paths: &[WrittenPath], place: &Place) {
        for path in paths {
            if place.quoted || place.top() || path.literal().is_none() {
                self.file(path.clone(), line, place);
            }
        }
        if place.quoted {
            return;
        }
        for directory in &place.directories {
            let conditional: Vec<_> = paths.iter().filter_map(WrittenPath::literal).collect();
            let module = Module::in_directory(name, directory, None, conditional);
            self.push(line, place, Target::Module(module));
        }
    }

    pub(super) fn record_call(
        &mut self,
        name: &proc_macro2::Ident,
        tokens: TokenStream,
        place: &Place,
    ) {
        let line = name.span().start().line;
        let name = name.unraw().to_string();
        if name == "include" {
            let argument: Vec<_> = tokens.into_iter().collect();
            if let Some(path) = WrittenPath::read(&argument) {
                let place = Place {
                    directories: vec![Directory::default()],
                    ..place.clone()
                };
                self.file(path, line, &place);
            }
            return;
        }
        if !STANDARD.split_whitespace().any(|known| known == name) {
            let within = place.within.clone();
            self.calls
                .push(Call::new(name.clone(), within, line, tokens.clone()));
        }
        let quoted = place.quoted
            || matches!(
                name.as_str(),
                "quote" | "quote_spanned" | "parse_quote" | "parse_quote_spanned"
            );
        let place = Place {
            quoted,
            ..place.clone()
        };
        self.scan(tokens, &place);
    }
}

impl Place {
    pub(super) fn new(within: Option<String>) -> Self {
        Self {
            within,
            quoted: false,
            directories: vec![Directory::default()],
        }
    }

    /// Outside every inline module.
    fn top(&self) -> bool {
        self.directories == [Directory::default()]
    }
}

/// The folders for the modules inside an inline module, which is below its
/// name or a path that an attribute gives it.
pub(in super::super) fn nested(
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
