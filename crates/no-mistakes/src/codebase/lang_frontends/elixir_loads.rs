//! Mix starts each test with its own application's test helper. Keep those
//! dependencies even when a direct import already selected one test.
use super::LangFactMap;
use no_mistakes_invocation::RepoPath;
use std::path::{Path, PathBuf};
use tree_sitter::Node;

pub(super) fn retain_visible(facts: &mut LangFactMap) {
    let paths: std::collections::BTreeSet<_> = facts.files.keys().cloned().collect();
    for file in facts.files.values_mut() {
        // Preserve literal probes for the plan's directory-link projection.
        file.resolved_imports.retain(|path| {
            if paths.contains(path) {
                return true;
            }
            facts
                .unresolved_loads
                .entry(file.path.clone())
                .or_default()
                .push(path.clone());
            false
        });
    }
}

pub(super) fn dependencies(
    path: &Path,
    roots: &[PathBuf],
    source: &str,
    tree: Option<&tree_sitter::Tree>,
    imports: &[String],
) -> (Vec<String>, Vec<PathBuf>) {
    // files_under has already restricted the input to these roots.
    let root = path
        .ancestors()
        .find(|dir| roots.iter().any(|r| r == dir))
        .unwrap();
    let mut loads = Vec::new();
    let tests = RepoPath::resolve_os_path(root, "test");
    if path.starts_with(&tests)
        && path
            .file_name()
            .and_then(|name| name.to_str())
            .is_some_and(|name| name.ends_with("_test.exs"))
    {
        loads.push(tests.join("test_helper.exs"));
    }
    let names = super::references::module_references(source, tree, imports, |call| {
        loads.extend(literal(call, source, path, root));
    });
    (names, loads)
}

fn literal(call: Node<'_>, source: &str, path: &Path, root: &Path) -> Option<PathBuf> {
    let target = call.child_by_field_name("target")?;
    if !matches!(
        &source[target.byte_range()],
        "Code.require_file" | "Code.compile_file"
    ) {
        return None;
    }
    let name = super::ast::first_arg_string(call, source)?;
    let args = super::ast::child_of_kind(call, "arguments")?;
    let mut cursor = args.walk();
    let mut rest = args
        .named_children(&mut cursor)
        .filter(|n| !n.is_extra())
        .skip(1);
    let base = match rest.next() {
        None => root,
        Some(dir) if &source[dir.byte_range()] == "__DIR__" && rest.next().is_none() => {
            path.parent()?
        }
        _ => return None,
    };
    Some(crate::codebase::ts_resolver::normalize_path(
        &RepoPath::resolve_os_path(base, &name),
    ))
}
