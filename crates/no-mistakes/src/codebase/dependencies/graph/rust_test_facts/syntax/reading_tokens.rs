//! Every place in a file that could read another file. Cargo dependencies bound
//! an uncertain file only when it has none of these.
use crate::fx::FxHashSet;
use proc_macro2::{Delimiter, LineColumn, TokenStream, TokenTree};
use syn::ext::IdentExt;

/// Names that read a file, hold a path, list or probe one, or run a program that
/// could.
const READERS: &[&str] = &[
    "Command",
    "File",
    "OpenOptions",
    "Path",
    "PathBuf",
    "WalkBuilder",
    "WalkDir",
    "canonicalize",
    "exists",
    "fs",
    "glob",
    "include",
    "include_bytes",
    "include_dir",
    "include_str",
    "is_dir",
    "is_file",
    "is_symlink",
    "metadata",
    "open",
    "read",
    "read_dir",
    "read_link",
    "read_to_end",
    "read_to_string",
    "symlink_metadata",
    "try_exists",
];

#[derive(Default)]
pub(super) struct Reading {
    pub(super) may_read: Vec<LineColumn>,
    /// The first string holding a path separator.
    pub(super) names_path: Option<LineColumn>,
    /// A `macro_rules!` body could read a file wherever it expands.
    pub(super) reading_macro: bool,
}

pub(super) fn scan(syntax: &syn::File, aliases: &FxHashSet<String>) -> Reading {
    let mut reading = Reading::default();
    let tokens = quote::ToTokens::to_token_stream(syntax);
    reading.walk(tokens, aliases, false);
    reading
}

impl Reading {
    fn walk(&mut self, tokens: TokenStream, aliases: &FxHashSet<String>, in_macro: bool) {
        let tokens: Vec<TokenTree> = tokens.into_iter().collect();
        let mut index = 0;
        while index < tokens.len() {
            let next = |offset: usize| tokens.get(index + offset);
            match &tokens[index] {
                // An import reads nothing. Its later uses are what count.
                TokenTree::Ident(name) if *name == "use" && !in_macro => {
                    while index < tokens.len() && !is_punct(tokens.get(index), ';') {
                        index += 1;
                    }
                }
                TokenTree::Ident(name) if is_punct(next(1), '!') => {
                    let at = name.span().start();
                    let name = name.unraw().to_string();
                    if name == "macro_rules" {
                        if let Some(TokenTree::Group(body)) = next(3) {
                            let before = self.may_read.len();
                            self.walk(body.stream(), aliases, true);
                            self.reading_macro |= self.may_read.len() > before;
                        }
                        index += 3;
                    } else if !in_macro
                        && matches!(name.as_str(), "include" | "include_str" | "include_bytes")
                    {
                        // Include analysis already judges these arguments.
                        index += 2;
                    } else {
                        self.name(&name, at, aliases);
                        if let Some(TokenTree::Group(arguments)) = next(2) {
                            self.walk(arguments.stream(), aliases, true);
                            index += 2;
                        }
                    }
                }
                TokenTree::Ident(name) => {
                    let at = name.span().start();
                    let name = name.unraw().to_string();
                    let method = index > 0 && is_punct(tokens.get(index - 1), '.');
                    if !(method && reads_a_handle(&name, next(1))) {
                        self.name(&name, at, aliases);
                    }
                }
                TokenTree::Punct(punct) if punct.as_char() == '#' => {
                    let skip = usize::from(is_punct(next(1), '!'));
                    if let Some(TokenTree::Group(attribute)) = next(1 + skip) {
                        if attribute.delimiter() == Delimiter::Bracket {
                            // Module paths and docs are judged elsewhere. Any
                            // other attribute may be a macro that reads.
                            if !names_module_or_doc(attribute.stream()) {
                                self.walk(attribute.stream(), aliases, true);
                            }
                            index += 1 + skip;
                        }
                    }
                }
                TokenTree::Punct(_) => {}
                TokenTree::Literal(literal) => self.literal(literal),
                TokenTree::Group(group) => self.walk(group.stream(), aliases, in_macro),
            }
            index += 1;
        }
    }

    fn name(&mut self, name: &str, at: LineColumn, aliases: &FxHashSet<String>) {
        if READERS.contains(&name) || aliases.contains(name) {
            self.may_read.push(at);
        }
    }

    fn literal(&mut self, literal: &proc_macro2::Literal) {
        let text = match syn::Lit::new(literal.clone()) {
            syn::Lit::Str(text) => text.value(),
            syn::Lit::ByteStr(bytes) => String::from_utf8_lossy(&bytes.value()).into(),
            syn::Lit::CStr(text) => String::from_utf8_lossy(text.value().to_bytes()).into(),
            _ => return,
        };
        let at = literal.span().start();
        if leaves_package(&text) {
            self.may_read.push(at);
        }
        if text.contains(['/', '\\']) {
            self.names_path.get_or_insert(at);
        }
    }
}

// An absolute path, a `..` step or the manifest directory can leave a package.
fn leaves_package(text: &str) -> bool {
    let absolute = text.strip_prefix('/').is_some_and(|rest| {
        rest.starts_with(|c: char| c.is_alphanumeric() || matches!(c, '.' | '_'))
    });
    absolute
        || text.starts_with("~/")
        || text.contains("CARGO_MANIFEST_DIR")
        || text.split(['/', '\\']).any(|part| part == "..")
}

// `lock.read()` and `file.read_to_string(&mut text)` read what is already open.
fn reads_a_handle(method: &str, arguments: Option<&TokenTree>) -> bool {
    let Some(TokenTree::Group(arguments)) = arguments else {
        return false;
    };
    let mut arguments = arguments.stream().into_iter();
    let buffer = match arguments.next() {
        None => true,
        first => {
            is_punct(first.as_ref(), '&')
                && matches!(arguments.next(), Some(TokenTree::Ident(word)) if word == "mut")
        }
    };
    buffer && matches!(method, "read" | "read_to_end" | "read_to_string")
}

fn is_punct(token: Option<&TokenTree>, wanted: char) -> bool {
    matches!(token, Some(TokenTree::Punct(punct)) if punct.as_char() == wanted)
}

fn names_module_or_doc(attribute: TokenStream) -> bool {
    matches!(
        attribute.into_iter().next(),
        Some(TokenTree::Ident(name)) if name == "path" || name == "doc"
    )
}
