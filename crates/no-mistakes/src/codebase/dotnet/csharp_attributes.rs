mod conditions;
mod resolve;

use super::types::{AttributeFacts, Import, MethodAttribute};
use resolve::candidates;
use tree_sitter::Node;

pub(super) struct AttributeFlags {
    pub filter_blocker: Option<&'static str>,
    pub has_assembly: bool,
    pub is_support: bool,
    pub imports: AttributeFacts,
}

pub(super) fn collect_attribute_flags(source: &str) -> AttributeFlags {
    let mut parser = tree_sitter::Parser::new();
    parser
        .set_language(&tree_sitter_c_sharp::LANGUAGE.into())
        .expect("compatible C# grammar");
    let tree = parser
        .parse(source, None)
        .expect("tree-sitter-c-sharp produces a syntax tree");
    let is_support = !tree.root_node().has_error();
    let mut local_symbols = false;
    let mut filter_blocker = (!is_support).then_some("Incomplete C# syntax tree");
    let mut has_assembly = false;
    let mut imports = AttributeFacts::default();
    let mut stack = vec![tree.root_node()];
    while let Some(node) = stack.pop() {
        match node.kind() {
            "preproc_define" | "preproc_undef" => local_symbols = true,
            "class_declaration" => {
                let mut cursor = node.walk();
                if node.named_children(&mut cursor).any(|child| {
                    child.kind() == "base_list"
                        || (child.kind() == "modifier" && &source[child.byte_range()] == "abstract")
                }) {
                    filter_blocker = Some("Inherited tests may run under another class");
                }
            }
            "using_directive" => {
                if let Some(import) = using_import(node, source) {
                    if node.child(0).is_some_and(|token| token.kind() == "global") {
                        imports.globals.push(import);
                    } else if let Some(scope) = node.parent() {
                        imports.local.push((scope.byte_range(), import));
                    }
                }
            }
            "global_attribute" => {
                let mut cursor = node.walk();
                if node
                    .children(&mut cursor)
                    .any(|tok| tok.kind() == "assembly")
                {
                    has_assembly = true;
                    filter_blocker = Some("Assembly attributes can affect other classes");
                }
            }
            "attribute" => {
                if let Some(name) = node.child_by_field_name("name") {
                    let normalized = attribute_name(name, source);
                    let method = node
                        .parent()
                        .and_then(|list| list.parent())
                        .is_some_and(|owner| owner.kind() == "method_declaration");
                    if matches!(
                        normalized.rsplit(['.', ':']).next(),
                        Some("SetUpFixture" | "SetUpFixtureAttribute")
                    ) {
                        filter_blocker = Some("NUnit setup can affect other classes");
                    }
                    if method {
                        let last = name.child_by_field_name("name").unwrap_or(name);
                        imports.methods.push(MethodAttribute {
                            owner: method_owner(node, source),
                            offset: node.start_byte(),
                            name: normalized,
                            verbatim: source[last.byte_range()].starts_with('@'),
                        });
                    }
                }
            }
            _ => {}
        }
        let mut cursor = node.walk();
        stack.extend(node.named_children(&mut cursor));
    }
    // Project symbols alone cannot decide a file with local directives.
    if local_symbols {
        for import in &mut imports.globals {
            import
                .conditions
                .iter_mut()
                .for_each(|(name, _)| name.clear());
        }
    }
    AttributeFlags {
        filter_blocker,
        has_assembly,
        is_support,
        imports,
    }
}

fn method_owner(attribute: Node<'_>, source: &str) -> Option<String> {
    let method = attribute.parent()?.parent()?;
    let class = method.parent()?.parent()?;
    if class.kind() != "class_declaration" {
        return None;
    }
    let name = identifier(&source[class.child_by_field_name("name")?.byte_range()]);
    name.chars()
        .all(|c| c.is_alphanumeric() || c == '_')
        .then(|| name.to_owned())
}

fn identifier(name: &str) -> &str {
    name.strip_prefix('@').unwrap_or(name)
}

// Read the parsed tokens so each identifier loses its own verbatim prefix.
// Preserve qualification (including global::) but omit comments and spacing.
fn attribute_name(node: Node<'_>, source: &str) -> String {
    let mut name = String::with_capacity(node.byte_range().len());
    let mut stack = vec![node];
    while let Some(part) = stack.pop() {
        if part.is_extra() {
            continue;
        }
        if part.child_count() == 0 {
            name.push_str(identifier(&source[part.byte_range()]));
        } else {
            stack.extend((0..part.child_count()).rev().filter_map(|i| part.child(i)));
        }
    }
    name
}

fn using_import(node: Node<'_>, source: &str) -> Option<Import> {
    let mut cursor = node.walk();
    if node
        .children(&mut cursor)
        .any(|child| child.kind() == "static")
    {
        return None;
    }
    let alias = node
        .child_by_field_name("name")
        .map(|n| attribute_name(n, source));
    let target = node
        .named_children(&mut cursor)
        .filter(|n| !n.is_extra())
        .last()?;
    Some(Import {
        conditions: conditions::guards(node, source),
        speculative: false,
        alias,
        target: attribute_name(target, source),
    })
}

pub(super) fn resolve_project_attributes(facts: &mut super::DotnetFactMap) {
    // Linked sources can run in any compiling project. Keep pending names
    // available for every membership and only ever clear the support flag.
    for (project, paths) in &facts.files_by_project {
        let owner = facts.projects.get(project);
        let globals: Vec<_> = paths
            .iter()
            .filter_map(|path| facts.files.get(path))
            .flat_map(|file| {
                file.attributes
                    .globals
                    .iter()
                    .filter_map(move |import| conditions::active(import, owner, &file.path))
            })
            .collect();
        for path in paths {
            if let Some(file) = facts.files.get_mut(path) {
                resolve_pending(file, &globals);
            }
        }
    }
}

pub(super) fn resolve_pending(file: &mut super::DotnetFileFacts, globals: &[Import]) {
    let facts = &file.attributes;
    for usage in &facts.methods {
        let targets = candidates(usage, &facts.local, globals);
        if targets.iter().any(|target| resolve::is_test(target)) {
            file.has_test_methods = true;
            file.is_support = false;
        }
        // A second class can use a custom test attribute. Once a file is
        // runnable, include every attributed method owner in its filter.
        if let Some(owner) = &usage.owner {
            file.test_classes.insert(owner.clone());
        } else {
            file.filter_blocker = Some("Unresolved C# test method owner");
        }
    }
}

#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
mod tests;
