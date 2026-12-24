//! The path of an `include!` or a `#[path]` as tokens write it. In the body of
//! a macro it can hold an argument of the call, so it need not be a literal.
use proc_macro2::{TokenStream, TokenTree};
use std::path::PathBuf;

#[derive(Clone, PartialEq)]
enum Part {
    Text(String),
    /// `$name`, or `stringify!($name)`.
    Argument,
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
            [TokenTree::Punct(dollar), TokenTree::Ident(_)] if dollar.as_char() == '$' => {
                Part::Argument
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
                    ("stringify", [TokenTree::Punct(_), TokenTree::Ident(_)]) => Part::Argument,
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

    pub(in super::super) fn arguments(&self) -> usize {
        let arguments = self.parts.iter().filter(|part| **part == Part::Argument);
        arguments.count()
    }

    /// The path with every argument replaced, or `None` when a part of it
    /// cannot be read.
    pub(in super::super) fn fill(&self, argument: &str) -> Option<String> {
        let texts = self.parts.iter().map(|part| match part {
            Part::Text(text) => Some(text.as_str()),
            Part::Argument => Some(argument),
            Part::Unknown => None,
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
        let plain = self.arguments() == 0 && !self.manifest_relative;
        plain.then(|| self.fill(""))?.map(PathBuf::from)
    }

    /// What the path ends in, when that holds the end of a file name.
    pub(in super::super) fn ending(&self) -> Option<String> {
        let read = self.parts.iter().rposition(|part| match part {
            Part::Text(_) => false,
            Part::Argument | Part::Unknown => true,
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

/// Every path that an attribute can give a module, under any condition.
pub(super) fn attribute_paths(attribute: TokenStream) -> Vec<WrittenPath> {
    let tokens: Vec<_> = attribute.into_iter().collect();
    let mut found = Vec::new();
    for argument in tokens.split(comma) {
        match argument {
            [TokenTree::Ident(name), TokenTree::Punct(equals), value @ ..]
                if name == "path" && equals.as_char() == '=' =>
            {
                found.extend(WrittenPath::read(value));
            }
            [TokenTree::Ident(name), TokenTree::Group(arguments)] if name == "cfg_attr" => {
                found.extend(emitted_paths(arguments.stream()));
            }
            _ => {}
        }
    }
    found
}

/// The paths in the arguments of a `cfg_attr`. The first one is the condition.
fn emitted_paths(arguments: TokenStream) -> Vec<WrittenPath> {
    let emitted = arguments.into_iter().skip_while(|token| !comma(token));
    attribute_paths(emitted.skip(1).collect())
}

pub(super) fn comma(token: &TokenTree) -> bool {
    matches!(token, TokenTree::Punct(mark) if mark.as_char() == ',')
}
