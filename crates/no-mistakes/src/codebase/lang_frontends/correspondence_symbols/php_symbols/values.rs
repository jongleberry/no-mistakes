use super::{children, qualified, resolve_class, spelling, text, walk};
use crate::codebase::lang_frontends::facts::SubjectSymbols;
use std::collections::{BTreeMap, BTreeSet};
use tree_sitter::Node;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum ImportKind {
    Class,
    Function,
    Const,
}

fn import_kind(node: Node<'_>, source: &str) -> Option<ImportKind> {
    let raw = text(node.child_by_field_name("type")?, source);
    if raw.eq_ignore_ascii_case("function") {
        Some(ImportKind::Function)
    } else if raw.eq_ignore_ascii_case("const") {
        Some(ImportKind::Const)
    } else {
        None
    }
}

pub(super) fn imports(
    node: Node<'_>,
    source: &str,
    mut visit: impl FnMut(ImportKind, String, String),
) {
    let grouped = node.child_by_field_name("body").is_some();
    // For non-grouped `use function A\b, C\d;`, tree-sitter-php attaches `type`
    // to the first clause and it applies to every clause in the declaration.
    let decl_kind = import_kind(node, source).or_else(|| {
        (!grouped)
            .then(|| {
                children(node)
                    .find(|part| part.kind() == "namespace_use_clause")
                    .and_then(|clause| import_kind(clause, source))
            })
            .flatten()
    });
    let prefix = children(node)
        .find(|part| part.kind() == "namespace_name")
        .map_or("", |part| text(part, source).trim_start_matches('\\'));
    walk(node, |clause| {
        if clause.kind() != "namespace_use_clause" {
            return;
        }
        let kind = import_kind(clause, source)
            .or(decl_kind)
            .unwrap_or(ImportKind::Class);
        let alias_node = clause.child_by_field_name("alias");
        let Some(target) = children(clause).find(|part| {
            Some(*part) != alias_node && matches!(part.kind(), "name" | "qualified_name")
        }) else {
            return;
        };
        let path = text(target, source).trim_start_matches('\\');
        let alias = alias_node.map_or_else(
            || path.rsplit('\\').next().unwrap_or(path),
            |alias| text(alias, source),
        );
        let full = spelling(prefix, path);
        if kind == ImportKind::Const {
            visit(kind, alias.to_owned(), constant_name(full));
        } else {
            visit(kind, alias.to_ascii_lowercase(), full);
        }
    });
}

// PHP folds namespace segments but compares the constant identifier verbatim.
fn constant_name(mut name: String) -> String {
    if let Some(end) = name.rfind('.') {
        name[..end].make_ascii_lowercase();
    }
    name
}

pub(super) struct PhpImports {
    pub(super) classes: BTreeMap<String, String>,
    pub(super) functions: BTreeMap<String, String>,
    pub(super) consts: BTreeSet<String>,
}

pub(super) fn record_reference(
    node: Node<'_>,
    source: &str,
    namespace: &str,
    imports: &PhpImports,
    symbols: &mut SubjectSymbols,
) {
    if node.kind() == "function_call_expression" {
        let Some(func) = node.child_by_field_name("function") else {
            return;
        };
        let raw = text(func, source);
        match func.kind() {
            "qualified_name" | "relative_name" => {
                symbols.php_function_references.insert(resolve_class(
                    namespace,
                    raw,
                    &imports.classes,
                ));
            }
            "name" => {
                let lower = raw.to_ascii_lowercase();
                if !imports.functions.contains_key(&lower) {
                    symbols
                        .php_function_fallbacks
                        .insert(qualified(namespace, raw), lower);
                }
            }
            _ => {}
        }
        return;
    }
    if matches!(node.kind(), "qualified_name" | "relative_name") {
        if is_const_reference(node) {
            let full = super::class_spelling(namespace, text(node, source), &imports.classes);
            symbols.php_const_references.insert(constant_name(full));
        }
        return;
    }
    if node.kind() == "name" && is_const_reference(node) {
        let raw = text(node, source);
        if !imports.consts.contains(raw) {
            symbols
                .php_const_fallbacks
                .insert(constant_name(spelling(namespace, raw)), raw.to_owned());
        }
    }
}

#[path = "values_const.rs"]
mod const_pos;
use const_pos::is_const_reference;
pub(super) use const_pos::record_declarations;
