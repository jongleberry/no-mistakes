//! Walks plain tokens for the modules, `include!`s and calls they hold.
use super::super::macros::STANDARD;
use super::super::model::{Module, Spot};
use super::super::written_path::{attribute_paths, WrittenPath};
use super::{exports, nested, Call, Directory, Target, Unexpanded, Within, Written};
use proc_macro2::{Delimiter, TokenStream, TokenTree};
use syn::ext::IdentExt;

#[derive(Clone)]
pub(super) struct Place {
    pub(super) within: Option<Within>,
    pub(super) spot: Spot,
    quoted: bool,
    directories: Vec<Directory>,
}

impl Unexpanded {
    pub(super) fn scan(&mut self, tokens: TokenStream, place: &Place) {
        let tokens: Vec<_> = tokens.into_iter().collect();
        let mut rest = tokens.as_slice();
        let mut paths = Vec::new();
        let mut exported = false;
        while let Some(first) = rest.first() {
            rest = match rest {
                [TokenTree::Punct(hash), TokenTree::Group(attribute), rest @ ..]
                    if hash.as_char() == '#' && attribute.delimiter() == Delimiter::Bracket =>
                {
                    paths.extend(attribute_paths(attribute.stream()));
                    exported |= exports(attribute.stream());
                    rest
                }
                [TokenTree::Ident(rules), TokenTree::Punct(bang), TokenTree::Ident(name), TokenTree::Group(body), rest @ ..]
                    if rules == "macro_rules" && bang.as_char() == '!' =>
                {
                    let nested = place.within.is_some();
                    let name = name.unraw().to_string();
                    self.definition(name, body.stream(), exported, nested);
                    exported = false;
                    rest
                }
                [TokenTree::Ident(rules), TokenTree::Punct(bang), TokenTree::Punct(_), TokenTree::Ident(_), TokenTree::Group(body), rest @ ..]
                    if rules == "macro_rules" && bang.as_char() == '!' =>
                {
                    // `macro_rules! $name`: which file calls it is not known.
                    let place = Place {
                        quoted: true,
                        ..place.clone()
                    };
                    self.scan(body.stream(), &place);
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
                        self.file(path, line, place, Some(""));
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
                    let name = name.unraw().to_string();
                    let mut inner = place.clone();
                    inner.directories = nested(&place.directories, Some(&name), &literal);
                    inner.spot.below.push(name);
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

    /// `child` names the module that the file is.
    fn file(&mut self, path: WrittenPath, line: usize, place: &Place, child: Option<&str>) {
        let path = if place.top() {
            path
        } else {
            path.below_unknown()
        };
        self.push(line, place, child, Target::File(path));
    }

    fn push(&mut self, line: usize, place: &Place, child: Option<&str>, target: Target) {
        self.written.push(Written {
            within: place.within.clone(),
            line,
            quoted: place.quoted,
            child: child.map(str::to_string),
            spot: place.spot.clone(),
            target,
        });
    }

    fn module(&mut self, name: &str, line: usize, paths: &[WrittenPath], place: &Place) {
        for path in paths {
            if place.quoted || place.top() || path.literal().is_none() {
                self.file(path.clone(), line, place, Some(name));
            }
        }
        if place.quoted {
            return;
        }
        for directory in &place.directories {
            let literal = paths.iter().filter_map(WrittenPath::literal);
            let conditional = literal.map(|path| (path, false)).collect();
            let module = Module::in_directory(name, directory, None, conditional);
            self.push(line, place, Some(name), Target::Module(module));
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
                self.file(path, line, &place, None);
            }
            return;
        }
        let quotes = matches!(
            name.as_str(),
            "quote" | "quote_spanned" | "parse_quote" | "parse_quote_spanned"
        );
        if !quotes && !STANDARD.split_whitespace().any(|known| known == name) {
            let call = Call::new(name.clone(), place, line, tokens.clone());
            self.calls.push(call);
        }
        let place = Place {
            quoted: place.quoted || quotes,
            ..place.clone()
        };
        self.scan(tokens, &place);
    }
}

impl Place {
    pub(super) fn new(within: Option<Within>, spot: Spot) -> Self {
        Self {
            within,
            spot,
            quoted: false,
            directories: vec![Directory::default()],
        }
    }

    /// Outside every inline module.
    fn top(&self) -> bool {
        self.directories == [Directory::default()]
    }
}
