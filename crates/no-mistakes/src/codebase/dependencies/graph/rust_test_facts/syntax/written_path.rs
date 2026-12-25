//! The path of an `include!` or a `#[path]` as tokens write it. In the body of
//! a macro it can hold an argument of the call, so it need not be a literal.
use super::unexpanded::{rounds, Bindings, Bound};
use proc_macro2::TokenTree;
use std::collections::BTreeSet;
use std::path::PathBuf;

mod attributes;
pub(super) use attributes::attribute_paths;

#[derive(Clone, PartialEq)]
enum Part {
    Text(String),
    /// `$name`, or `stringify!($name)`.
    Argument(String),
    Unknown,
}

#[derive(Clone)]
pub(in super::super) struct WrittenPath {
    /// Below `CARGO_MANIFEST_DIR`, not beside the file.
    pub(in super::super) manifest_relative: bool,
    parts: Vec<Part>,
}

impl WrittenPath {
    /// `None` for a path below `OUT_DIR`: that file is generated, so it is none
    /// of the repository's.
    pub(super) fn read(tokens: &[TokenTree]) -> Option<Self> {
        let mut path = Self {
            manifest_relative: false,
            parts: Vec::new(),
        };
        path.push(tokens)?;
        Some(path)
    }

    /// The same path below a folder that is not known.
    pub(super) fn below_unknown(mut self) -> Self {
        if !self.manifest_relative {
            let folder = [Part::Unknown, Part::Text("/".to_string())];
            self.parts.splice(0..0, folder);
        }
        self
    }

    fn push(&mut self, tokens: &[TokenTree]) -> Option<()> {
        let part = match tokens {
            [TokenTree::Literal(literal)] => match syn::Lit::new(literal.clone()) {
                syn::Lit::Str(text) => Part::Text(text.value()),
                syn::Lit::Int(number) => Part::Text(number.base10_digits().to_string()),
                _ => Part::Unknown,
            },
            [TokenTree::Punct(dollar), TokenTree::Ident(name)] if dollar.as_char() == '$' => {
                Part::Argument(name.to_string())
            }
            [.., TokenTree::Ident(name), TokenTree::Punct(bang), TokenTree::Group(arguments)]
                if bang.as_char() == '!' =>
            {
                let arguments: Vec<_> = arguments.stream().into_iter().collect();
                match (name.to_string().as_str(), arguments.as_slice()) {
                    ("concat", arguments) => {
                        for argument in arguments.split(comma).filter(|part| !part.is_empty()) {
                            self.push(argument)?;
                        }
                        return Some(());
                    }
                    ("stringify", [TokenTree::Ident(name)]) => Part::Text(name.to_string()),
                    ("stringify", [TokenTree::Punct(_), TokenTree::Ident(name)]) => {
                        Part::Argument(name.to_string())
                    }
                    ("env", [TokenTree::Literal(variable), ..]) => {
                        match variable.to_string().as_str() {
                            "\"OUT_DIR\"" => return None,
                            "\"CARGO_MANIFEST_DIR\"" if self.parts.is_empty() => {
                                self.manifest_relative = true;
                                return Some(());
                            }
                            _ => Part::Unknown,
                        }
                    }
                    _ => Part::Unknown,
                }
            }
            _ => Part::Unknown,
        };
        self.parts.push(part);
        Some(())
    }

    /// The path for each time that a call repeats it, with what the call gives
    /// its parameters. `None` when that cannot be told.
    pub(in super::super) fn bind(&self, all: Option<&Bindings>) -> Option<Vec<Self>> {
        let arguments = self.parts.iter().filter_map(|part| match part {
            Part::Argument(name) => Some(name.clone()),
            _ => None,
        });
        let names: BTreeSet<String> = arguments.collect();
        if names.is_empty() {
            return Some(vec![self.clone()]);
        }
        let rounds = rounds(&names, all?)?;
        let paths = rounds.iter().filter_map(|round| self.with(round));
        Some(paths.collect())
    }

    /// `None` for a path below `OUT_DIR`.
    fn with(&self, round: &Bindings) -> Option<Self> {
        let mut path = Self {
            manifest_relative: self.manifest_relative,
            parts: Vec::new(),
        };
        for part in &self.parts {
            match part {
                Part::Argument(name) => match round.get(name) {
                    Some(Bound::One(value)) => match value.as_slice() {
                        [TokenTree::Ident(name)] => path.parts.push(Part::Text(name.to_string())),
                        value => path.push(value)?,
                    },
                    _ => path.parts.push(Part::Unknown),
                },
                part => path.parts.push(part.clone()),
            }
        }
        Some(path)
    }

    /// The whole path, or `None` when a part of it cannot be read.
    pub(in super::super) fn text(&self) -> Option<String> {
        let texts = self.parts.iter().map(|part| match part {
            Part::Text(text) => Some(text.as_str()),
            Part::Argument(_) | Part::Unknown => None,
        });
        let path = texts.collect::<Option<String>>()?;
        Some(if self.manifest_relative {
            path.trim_start_matches('/').to_string()
        } else {
            path
        })
    }

    /// The path as an attribute gives it to a module.
    pub(super) fn literal(&self) -> Option<PathBuf> {
        let path = self.text().filter(|_| !self.manifest_relative);
        path.map(PathBuf::from)
    }

    /// What the path ends in, when that holds the end of a file name.
    pub(in super::super) fn ending(&self) -> Option<String> {
        let read = self.parts.iter().rposition(|part| match part {
            Part::Text(_) => false,
            Part::Argument(_) | Part::Unknown => true,
        });
        let mut known: Vec<&str> = Vec::new();
        let texts = self.parts[read.map_or(0, |at| at + 1)..].iter();
        let text: String = texts
            .filter_map(|part| match part {
                Part::Text(text) => Some(text.as_str()),
                _ => None,
            })
            .collect();
        for part in text.split('/') {
            match part {
                "" | "." if !known.is_empty() => {}
                ".." => {
                    known.pop();
                    if known.is_empty() {
                        known.push("");
                    }
                }
                part => known.push(part),
            }
        }
        let (stem, extension) = known.last()?.rsplit_once('.')?;
        (!stem.is_empty() && !extension.is_empty()).then(|| known.join("/"))
    }
}

pub(super) fn comma(token: &TokenTree) -> bool {
    matches!(token, TokenTree::Punct(mark) if mark.as_char() == ',')
}
