//! Every place in a file that could read another file. Cargo dependencies bound
//! an uncertain file only when its package and dependencies have none of these.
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
    /// Every string holding a path separator.
    pub(super) names_path: Vec<LineColumn>,
}

pub(super) fn scan(syntax: &syn::File) -> Reading {
    let mut reading = Reading::default();
    reading.walk(quote::ToTokens::to_token_stream(syntax));
    reading
}

impl Reading {
    // A name counts wherever it appears, imports included, so no rename or
    // re-export can hide one.
    fn walk(&mut self, tokens: TokenStream) {
        let tokens: Vec<TokenTree> = tokens.into_iter().collect();
        let mut index = 0;
        while index < tokens.len() {
            let next = |offset: usize| tokens.get(index + offset);
            match &tokens[index] {
                TokenTree::Ident(name) => {
                    if READERS.contains(&name.unraw().to_string().as_str()) {
                        self.may_read.push(name.span().start());
                    }
                }
                TokenTree::Punct(punct) if punct.as_char() == '#' => {
                    let skip = usize::from(is_punct(next(1), '!'));
                    if let Some(TokenTree::Group(attribute)) = next(1 + skip) {
                        // A literal module path or doc is judged elsewhere.
                        let written = attribute.delimiter() == Delimiter::Bracket
                            && is_module_path_or_doc(attribute.stream());
                        index += if written { 1 + skip } else { 0 };
                    }
                }
                TokenTree::Punct(_) => {}
                TokenTree::Literal(literal) => self.literal(literal),
                TokenTree::Group(group) => self.walk(group.stream()),
            }
            index += 1;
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
            self.names_path.push(at);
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

fn is_punct(token: Option<&TokenTree>, wanted: char) -> bool {
    matches!(token, Some(TokenTree::Punct(punct)) if punct.as_char() == wanted)
}

// `path = "..."` or `doc = "..."`, and nothing that could expand to a read.
fn is_module_path_or_doc(attribute: TokenStream) -> bool {
    let tokens: Vec<TokenTree> = attribute.into_iter().collect();
    matches!(
        tokens.as_slice(),
        [TokenTree::Ident(name), equals, TokenTree::Literal(_)]
            if (name == "path" || name == "doc") && is_punct(Some(equals), '=')
    )
}

#[cfg(test)]
mod tests;
