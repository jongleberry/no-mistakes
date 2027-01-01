use crate::codebase::lang_frontends::declaration_lines::unzip_declaration_records;
use crate::codebase::ts_source::SourceStore;
use std::path::Path;

mod aliases;
mod extension_reads;
mod extract;
mod extract_ast;
pub(crate) mod file_reads;
pub(super) mod http;
pub(crate) mod invocations;
mod patterns;
mod test_declarations;
use extract::{extract_declarations, extract_references};
use patterns::swift_interpolation_regex;

use super::exports::extract_export_facts;
use super::imports::extract_swift_imports;
use super::SwiftFileFacts;

#[derive(Clone, Copy)]
pub(super) struct SwiftDemand {
    exports: bool,
    pub(super) invocations: bool,
}

impl SwiftDemand {
    pub(super) const PLAN: Self = Self {
        exports: false,
        invocations: false,
    };

    pub(super) fn analysis(invocations: bool) -> Self {
        Self {
            exports: true,
            invocations,
        }
    }
}

pub(super) fn parse_swift_file_with_sources(
    path: &Path,
    target: Option<(String, bool)>,
    sources: Option<&SourceStore>,
    demand: SwiftDemand,
) -> Option<SwiftFileFacts> {
    // Swift rejects a file that is not UTF-8. The caller records it as unread.
    // ast-grep-ignore: no-discarded-source-read
    let source = SourceStore::read_prepared_or_open(sources, path).ok()?;
    let code_mask = crate::codebase::rules::swift_code_mask(&source);
    let declaration_mask = crate::codebase::rules::swift_declaration_mask(&source);
    let tree = parse_tree(&source);
    let records = extract_declarations(&tree, &source, &declaration_mask);
    let (declarations, declaration_lines, declaration_kinds) = unzip_declaration_records(records);
    let test_target = target.as_ref().is_some_and(|(_, test)| *test);
    let mut file = SwiftFileFacts {
        path: path.to_path_buf(),
        target: target.map(|(name, _)| name),
        imports: extract_swift_imports(&declaration_mask),
        declarations,
        declaration_lines,
        declaration_kinds,
        references: extract_references(&code_mask),
        http_call_facts: Vec::new(),
        routes: Vec::new(),
        ..Default::default()
    };
    extension_reads::collect(tree.root_node(), &source, &mut file);
    file.has_parse_error = tree.root_node().has_error();
    if http::may_have_facts(&code_mask) || http::may_have_facts(&declaration_mask) {
        http::collect(&tree, &source, &mut file);
    }
    if source.contains('"') {
        file.file_reads = file_reads::extract_swift_file_reads(&tree, &source);
    }
    if demand.invocations {
        file.invocations =
            invocations::extract_swift_invocations(&tree, &source, file.target.as_deref());
    }
    if test_target || source.contains("typealias") {
        file.is_support = test_declarations::collect(&tree, &source, &mut file, test_target);
    }
    // Export visibility and dead-export hints share the same walk.
    if demand.exports {
        let is_main_file = path.file_name().and_then(|n| n.to_str()) == Some("main.swift");
        file.exports = extract_export_facts(&tree, &source, is_main_file);
        file.exports
            .local_uses
            .retain(|name| file.declarations.binary_search(name).is_ok());
    }
    Some(file)
}

pub(super) use aliases::retain_shadowed_tests;

/// Source files are parsed once: route, test-declaration and export extraction
/// all read this tree. The manifest reader also parses with it: a manifest as
/// written, the targets of each helper call that was written out, and the whole
/// manifest again only when something in it was written out.
pub(super) fn parse_tree(source: &str) -> tree_sitter::Tree {
    let mut parser = tree_sitter::Parser::new();
    parser
        .set_language(&tree_sitter_swift::LANGUAGE.into())
        .expect("compatible Swift grammar");
    parser
        .parse(source, None)
        .expect("tree-sitter-swift produces a tree")
}

fn swift_path_pattern(path: &str) -> String {
    swift_interpolation_regex()
        .replace_all(path, "*")
        .into_owned()
}

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod tests;
