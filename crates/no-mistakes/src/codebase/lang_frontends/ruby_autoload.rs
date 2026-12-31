use std::collections::BTreeSet;
use tree_sitter::Node;

#[derive(Default)]
pub(super) struct Loads {
    pub(super) literals: Vec<String>,
    // The Ruby visitor walks statements in source order. An extension applies
    // to its own class or module, never to another nested declaration.
    extended: BTreeSet<usize>,
    pub(super) imports: Vec<String>,
}

impl Loads {
    pub(super) fn record(&mut self, source: &str, node: Node<'_>) {
        if node.kind() != "call" {
            return;
        }
        match node
            .child_by_field_name("method")
            .map(|m| &source[m.byte_range()])
        {
            Some("load")
                if node
                    .child_by_field_name("receiver")
                    .is_none_or(|r| matches!(&source[r.byte_range()], "Kernel" | "::Kernel")) =>
            {
                if let Some(path) = node
                    .child_by_field_name("arguments")
                    .and_then(|args| args.named_child(0))
                    .and_then(|arg| literal(source, arg))
                {
                    self.literals.push(path);
                }
            }
            Some("extend") => self.extend(source, node),
            Some("autoload") => {
                if let Some(load) = self.feature(source, node) {
                    // Standalone Minitest puts the configured suite's lib on LOAD_PATH.
                    let feature = load.strip_suffix(".rb").unwrap_or(&load);
                    self.imports.push(feature.to_owned());
                    self.imports.push(format!("lib/{feature}"));
                }
            }
            _ => {}
        }
    }

    fn extend(&mut self, source: &str, node: Node<'_>) {
        let Some(scope) = owner(source, node) else {
            return;
        };
        if node.child_by_field_name("arguments").is_some_and(|args| {
            let mut cursor = args.walk();
            let mut names = args.named_children(&mut cursor);
            names.any(|arg| {
                matches!(
                    &source[arg.byte_range()],
                    "ActiveSupport::Autoload" | "::ActiveSupport::Autoload"
                )
            })
        }) {
            self.extended.insert(scope.id());
        }
    }

    fn feature(&self, source: &str, node: Node<'_>) -> Option<String> {
        let args = node.child_by_field_name("arguments")?;
        let mut cursor = args.walk();
        let mut values = args.named_children(&mut cursor).filter(|n| !n.is_extra());
        let name = values.next()?;
        if name.kind() != "simple_symbol" {
            return None;
        }
        if let Some(path) = values.next() {
            return literal(source, path);
        }
        let scope = owner(source, node)?;
        if !self.extended.contains(&scope.id()) {
            return None;
        }
        let constant = source[name.byte_range()].strip_prefix(':')?;
        valid_constant(constant).then_some(())?;
        let namespace = namespace(source, scope)?;
        Some(super::zeitwerk::autoload_rel(&format!(
            "{namespace}::{constant}"
        )))
    }
}

fn literal(source: &str, path: Node<'_>) -> Option<String> {
    if path.kind() != "string" || path.named_child_count() != 1 {
        return None;
    }
    let content = path.named_child(0)?;
    (content.kind() == "string_content").then(|| source[content.byte_range()].to_owned())
}

// Only eager_autoload preserves the default path here. In particular,
// autoload_at and autoload_under override it, and arbitrary blocks can rebind self.
fn owner<'a>(source: &str, node: Node<'a>) -> Option<Node<'a>> {
    if node
        .child_by_field_name("receiver")
        .is_some_and(|r| r.kind() != "self")
    {
        return None;
    }
    let mut parent = node.parent()?;
    loop {
        match parent.kind() {
            "module" | "class" => return Some(parent),
            "body_statement" | "block_body" => {}
            "do_block" | "block" => {
                let call = parent.parent()?;
                let method = call.child_by_field_name("method")?;
                if &source[method.byte_range()] != "eager_autoload"
                    || call.child_by_field_name("receiver").is_some()
                {
                    return None;
                }
                parent = call;
            }
            _ => return None,
        }
        parent = parent.parent()?;
    }
}

fn namespace(source: &str, mut scope: Node<'_>) -> Option<String> {
    let mut names = Vec::new();
    loop {
        let name = &source[scope.child_by_field_name("name")?.byte_range()];
        let bare = name.trim_start_matches("::");
        bare.split("::").all(valid_constant).then_some(())?;
        names.push(bare);
        if name.starts_with("::") {
            break;
        }
        let parent = scope.parent()?;
        if parent.kind() == "program" {
            break;
        }
        if name.contains("::") || parent.kind() != "body_statement" {
            return None;
        }
        scope = parent.parent()?;
    }
    names.reverse();
    Some(names.join("::"))
}

fn valid_constant(name: &str) -> bool {
    name.starts_with(char::is_uppercase) && name.chars().all(|c| c.is_alphanumeric() || c == '_')
}

use std::path::{Path, PathBuf};

/// Unlike require, load uses the exact filename. RSpec prepends lib and then spec to $LOAD_PATH.
pub(super) fn resolve(
    literal: &str,
    file: &Path,
    roots: &[PathBuf],
    sources: &super::SourceStore,
) -> Option<PathBuf> {
    let app = roots
        .iter()
        .filter(|root| file.starts_with(root))
        .max_by_key(|root| root.components().count())?;
    let relative = Path::new(literal);
    let explicit =
        relative.is_absolute() || relative.starts_with(".") || relative.starts_with("..");
    let bases: &[&str] = if explicit {
        &[""]
    } else {
        &["spec", "lib", ""]
    };
    bases
        .iter()
        .map(|base| crate::codebase::ts_resolver::normalize_path(&app.join(base).join(relative)))
        .find(|path| sources.inventory().id_for_normalized_path(path).is_some())
}
