use super::{facts::SubjectSymbols, LangFactMap};
use std::path::Path;
use tree_sitter::Node;

/// Whether `go test` discovers this package-level function in a `_test.go` file.
pub(crate) fn test_function(facts: &LangFactMap, file: &Path, name: &str) -> bool {
    facts
        .files
        .get(file)
        .and_then(|file| file.go_names.as_ref())
        .is_some_and(|symbols| symbols.go_tests.contains(name))
}

/// Only test files need runner facts. Inspect top-level declarations once
/// import aliases are known, using the same tree as the symbol walker.
pub(super) fn file_symbols(
    file: &Path,
    tree: &tree_sitter::Tree,
    source: &str,
) -> Option<SubjectSymbols> {
    let mut symbols = super::correspondence_symbols::go_names(tree, source)?;
    if !file
        .file_name()
        .and_then(|name| name.to_str())
        .is_some_and(|name| !name.starts_with(['.', '_']) && name.ends_with("_test.go"))
    {
        return Some(symbols);
    }
    let root = tree.root_node();
    let mut cursor = root.walk();
    for node in root
        .named_children(&mut cursor)
        .filter(|node| node.kind() == "function_declaration")
    {
        if let Some(ident) = node.child_by_field_name("name") {
            let name = &source[ident.byte_range()];
            if runner_function(node, name, source, &symbols) {
                symbols.go_tests.insert(name.to_owned());
            }
        }
    }
    Some(symbols)
}

fn runner_function(node: Node<'_>, name: &str, source: &str, symbols: &SubjectSymbols) -> bool {
    let Some((_, expected)) = [
        ("Test", "T"),
        ("Benchmark", "B"),
        ("Fuzz", "F"),
        ("Example", ""),
    ]
    .into_iter()
    .find(|(prefix, _)| {
        name.strip_prefix(prefix)
            .is_some_and(|rest| rest.chars().next().is_none_or(|ch| !ch.is_lowercase()))
    }) else {
        return false;
    };
    if node.child_by_field_name("result").is_some()
        || node.child_by_field_name("type_parameters").is_some()
    {
        return false;
    }
    let Some(params) = node.child_by_field_name("parameters") else {
        return false;
    };
    let mut cursor = params.walk();
    let mut args = params.named_children(&mut cursor).filter(|n| !n.is_extra());
    if expected.is_empty() {
        return args.next().is_none()
            && node
                .child_by_field_name("body")
                .is_some_and(|body| has_output(body, source));
    }
    let Some(arg) = args.next() else { return false };
    if args.next().is_some()
        || arg.kind() != "parameter_declaration"
        || arg.children_by_field_name("name", &mut arg.walk()).count() > 1
    {
        return false;
    }
    testing_parameter(arg, source, symbols, expected, name == "TestMain")
}

fn testing_parameter(
    arg: Node<'_>,
    source: &str,
    symbols: &SubjectSymbols,
    expected: &str,
    main: bool,
) -> bool {
    let Some(pointer) = arg
        .child_by_field_name("type")
        .filter(|ty| ty.kind() == "pointer_type")
    else {
        return false;
    };
    let Some(ty) = pointer.named_child(0) else {
        return false;
    };
    let qualifier = ty
        .child_by_field_name("package")
        .map_or(".", |pkg| &source[pkg.byte_range()]);
    let ident = ty.child_by_field_name("name").unwrap_or(ty);
    let actual = &source[ident.byte_range()];
    (actual == expected || (main && actual == "M"))
        && symbols
            .go_import_aliases
            .get("testing")
            .is_some_and(|aliases| {
                aliases
                    .iter()
                    .any(|alias| alias.as_deref().unwrap_or("testing") == qualifier)
            })
}

// Go only runs examples whose final comment group specifies expected output.
fn has_output(body: Node<'_>, source: &str) -> bool {
    let mut cursor = body.walk();
    let mut output = None;
    let mut previous = None;
    // Traverse leaves in source order, including comments nested in blocks.
    // Statements end a group but only a later comment can replace its result.
    loop {
        if cursor.goto_first_child() {
            continue;
        }
        let child = cursor.node();
        if child.kind() == "comment" {
            if previous != Some(child.start_position().row) {
                output = None;
            }
            // Go removes leading empty lines from the final comment group.
            output = output.or_else(|| output_marker(&source[child.byte_range()]));
            previous = Some(child.end_position().row + 1);
        } else {
            previous = None;
        }
        while !cursor.goto_next_sibling() {
            if !cursor.goto_parent() {
                return output.unwrap_or(false);
            }
        }
    }
}

fn output_marker(comment: &str) -> Option<bool> {
    let text = comment
        .strip_prefix("//")
        .or_else(|| {
            comment
                .strip_prefix("/*")
                .and_then(|body| body.strip_suffix("*/"))
        })
        .unwrap_or(comment)
        .trim_start()
        .to_ascii_lowercase();
    (!text.is_empty()).then(|| text.starts_with("output:") || text.starts_with("unordered output:"))
}
