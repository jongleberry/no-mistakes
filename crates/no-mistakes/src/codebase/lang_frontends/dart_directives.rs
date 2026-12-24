//! The directives at the top of a Dart file, and those that cannot be read.
use tree_sitter::{Node, Parser, Tree};

/// What a directive makes of the file that its URI names.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum DartLink {
    Import,
    Export,
    /// The file is a part of this library.
    Part,
    /// This file is a part of that library.
    PartOf,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct DartUri {
    pub(super) link: DartLink,
    pub(super) line: u32,
    pub(super) uri: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(super) struct DartDirectives {
    pub(super) uris: Vec<DartUri>,
    /// The line and the name of a `part of` that names a library, not a file.
    pub(super) part_of_name: Option<(u32, String)>,
    pub(super) unreadable: Vec<u32>,
}

pub(super) fn parse(source: &str) -> Tree {
    let mut parser = Parser::new();
    parser
        .set_language(&tree_sitter_dart::LANGUAGE.into())
        .expect("compatible Dart grammar");
    parser
        .parse(source, None)
        .expect("a parser with a language and no time limit gives a tree")
}

/// Directives come before every declaration, so a syntax error further down does
/// not matter here.
pub(super) fn read(tree: &Tree, source: &str) -> DartDirectives {
    let mut found = DartDirectives::default();
    let root = tree.root_node();
    let mut read_lines = Vec::new();
    let mut error = None;
    let mut end = source.len();
    let mut cursor = root.walk();
    for node in root.children(&mut cursor) {
        let link = match node.kind() {
            "ERROR" => {
                error.get_or_insert(node.start_byte());
                continue;
            }
            // A comment of any kind can stand between directives.
            _ if node.is_extra() => continue,
            "script_tag" => continue,
            "library_name" if !node.has_error() && node.child_by_field_name("uri").is_none() => {
                continue
            }
            "import_or_export" if first_named(node, "library_export") => DartLink::Export,
            "import_or_export" => DartLink::Import,
            "part_directive" => DartLink::Part,
            "part_of_directive" => DartLink::PartOf,
            // `import foo;` is read as a variable `foo` of the type `import`.
            kind if kind == "library_name" || starts_directive(unannotated(node, source)) => {
                read_lines.push(line(node));
                found.unreadable.push(line(node));
                continue;
            }
            _ => {
                end = node.end_byte();
                break;
            }
        };
        read_lines.push(line(node));
        read_directive(node, link, source, &mut found);
    }
    // After an error, a directive can be in the error or in what looks like the
    // first declaration.
    if let Some(start) = error {
        let first = source[..start].matches('\n').count() as u32 + 1;
        let lines = source[start..end].lines().zip(first..);
        let mut lost =
            lines.filter(|(text, line)| starts_directive(text) && !read_lines.contains(line));
        found.unreadable.extend(lost.next().map(|(_, line)| line));
    }
    found.unreadable.sort_unstable();
    found
}

fn read_directive(node: Node<'_>, link: DartLink, source: &str, found: &mut DartDirectives) {
    let mut uris = Vec::new();
    collect_uris(node, &mut uris);
    let mut readable = !node.has_error();
    for uri in &uris {
        match uri_text(*uri, source) {
            Some(value) => found.uris.push(DartUri {
                link,
                line: line(*uri),
                uri: value,
            }),
            None => readable = false,
        }
    }
    let first = line(node);
    if uris.is_empty() {
        let mut cursor = node.walk();
        let name = node
            .named_children(&mut cursor)
            .find(|child| child.kind() == "dotted_identifier_list");
        match name {
            Some(name) => found.part_of_name = Some((first, text(name, source).to_string())),
            None => readable = false,
        }
    }
    if !readable {
        found.unreadable.push(first);
    }
}

/// A conditional import has a URI for each platform, and each is a real link.
fn collect_uris<'tree>(node: Node<'tree>, uris: &mut Vec<Node<'tree>>) {
    if node.kind() == "uri" {
        uris.push(node);
        return;
    }
    let mut cursor = node.walk();
    for child in node.named_children(&mut cursor) {
        collect_uris(child, uris);
    }
}

/// Adjacent strings are one string. An interpolation or an escape is not read.
fn uri_text(uri: Node<'_>, source: &str) -> Option<String> {
    let literal = uri.named_child(0)?;
    let mut value = String::new();
    let mut cursor = literal.walk();
    for piece in literal.named_children(&mut cursor) {
        let written = text(piece, source);
        let raw = written.strip_prefix('r');
        let quoted = raw.unwrap_or(written);
        let inner = ["'''", "\"\"\"", "'", "\""]
            .iter()
            .find_map(|quote| quoted.strip_prefix(quote)?.strip_suffix(quote))?;
        if raw.is_none() && inner.contains(['$', '\\']) {
            return None;
        }
        value.push_str(inner);
    }
    (!value.is_empty()).then_some(value)
}

fn first_named(node: Node<'_>, kind: &str) -> bool {
    node.named_child(0)
        .is_some_and(|child| child.kind() == kind)
}

fn line(node: Node<'_>) -> u32 {
    node.start_position().row as u32 + 1
}

/// The text of a declaration after its annotations.
fn unannotated<'a>(node: Node<'_>, source: &'a str) -> &'a str {
    let mut cursor = node.walk();
    let start = node
        .children(&mut cursor)
        .find(|child| !child.is_extra() && child.kind() != "annotation")
        .map_or(node.start_byte(), |child| child.start_byte());
    source.get(start..node.end_byte()).unwrap_or_default()
}

/// These words cannot name a type, so a declaration that starts with one is a
/// function of that name.
fn starts_directive(line: &str) -> bool {
    let line = line.trim_start();
    let end = line
        .find(|letter: char| !letter.is_alphanumeric() && letter != '_')
        .unwrap_or(line.len());
    let (word, rest) = line.split_at(end);
    matches!(word, "import" | "export" | "part" | "library")
        && !rest.trim_start().starts_with(['(', '<'])
}

fn text<'a>(node: Node<'_>, source: &'a str) -> &'a str {
    source.get(node.byte_range()).unwrap_or_default()
}

#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
#[path = "dart_directives_tests.rs"]
mod tests;
