use super::types::AttributeAliases;
use tree_sitter::Node;

pub(super) struct AttributeFlags {
    pub has_xunit: bool,
    pub has_assembly: bool,
    pub is_support: bool,
    pub aliases: AttributeAliases,
}

pub(super) fn collect_attribute_flags(source: &str) -> AttributeFlags {
    let mut parser = tree_sitter::Parser::new();
    parser
        .set_language(&tree_sitter_c_sharp::LANGUAGE.into())
        .expect("compatible C# grammar");
    let tree = parser
        .parse(source, None)
        .expect("tree-sitter-c-sharp produces a syntax tree");
    let mut is_support = !tree.root_node().has_error();
    let mut has_xunit = false;
    let mut has_assembly = false;
    let mut aliases = AttributeAliases::default();
    let mut local = Vec::new();
    let mut stack = vec![tree.root_node()];
    while let Some(node) = stack.pop() {
        match node.kind() {
            "using_directive" => {
                if let Some((alias, target)) = using_alias(node, source) {
                    let is_test = is_test_method_attribute(&target);
                    if node.child(0).is_some_and(|token| token.kind() == "global") {
                        if is_test {
                            aliases.global_tests.push(alias.to_owned());
                        }
                    } else if let Some(scope) = node.parent() {
                        local.push((scope.byte_range(), alias, is_test));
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
                }
            }
            "attribute" => {
                if let Some(name) = node.child_by_field_name("name") {
                    let normalized = attribute_name(name, source);
                    has_xunit |= is_xunit_test_attribute(&normalized);
                    if node
                        .parent()
                        .and_then(|list| list.parent())
                        .is_some_and(|owner| owner.kind() == "method_declaration")
                    {
                        if is_test_method_attribute(&normalized) {
                            is_support = false;
                        } else if name.kind() == "identifier" {
                            aliases.methods.push((node.start_byte(), normalized));
                        }
                    }
                }
            }
            _ => {}
        }
        let mut cursor = node.walk();
        stack.extend(node.named_children(&mut cursor));
    }
    // The syntax walk visits attributes before their using directives. Match
    // the innermost visible alias before considering project-wide imports.
    aliases.methods.retain(|(offset, name)| {
        let binding = local
            .iter()
            .filter(|(scope, alias, _)| scope.contains(offset) && matches_alias(alias, name))
            .min_by_key(|(scope, _, _)| scope.len());
        if let Some((_, _, test)) = binding {
            is_support &= !test;
        }
        binding.is_none()
    });
    AttributeFlags {
        has_xunit,
        has_assembly,
        is_support,
        aliases,
    }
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

fn using_alias<'a>(node: Node<'_>, source: &'a str) -> Option<(&'a str, String)> {
    let name = node.child_by_field_name("name")?;
    let mut cursor = node.walk();
    let target = node
        .named_children(&mut cursor)
        .find(|child| child.start_byte() > name.end_byte() && !child.is_extra())?;
    Some((
        identifier(&source[name.byte_range()]),
        attribute_name(target, source),
    ))
}

fn matches_alias(alias: &str, name: &str) -> bool {
    alias == name || alias.strip_suffix("Attribute") == Some(name)
}

fn is_xunit_test_attribute(name: &str) -> bool {
    matches!(
        name,
        "Fact"
            | "Theory"
            | "FactAttribute"
            | "TheoryAttribute"
            | "Xunit.Fact"
            | "Xunit.Theory"
            | "Xunit.FactAttribute"
            | "Xunit.TheoryAttribute"
            | "global::Xunit.Fact"
            | "global::Xunit.Theory"
            | "global::Xunit.FactAttribute"
            | "global::Xunit.TheoryAttribute"
    )
}

fn is_test_method_attribute(raw: &str) -> bool {
    let name = raw.rsplit(['.', ':']).next().unwrap_or_default().trim();
    matches!(
        name.strip_suffix("Attribute").unwrap_or(name),
        "Fact"
            | "Theory"
            | "Test"
            | "TestCase"
            | "TestCaseSource"
            | "TestMethod"
            | "DataTestMethod"
            | "STATestMethod"
    )
}

pub(super) fn apply_global_aliases(facts: &mut super::DotnetFactMap) {
    for paths in facts.files_by_project.values() {
        let aliases: Vec<_> = paths
            .iter()
            .filter_map(|path| facts.files.get(path))
            .flat_map(|file| file.aliases.global_tests.iter().cloned())
            .collect();
        if aliases.is_empty() {
            continue;
        }
        for path in paths {
            if let Some(file) = facts.files.get_mut(path) {
                if file
                    .aliases
                    .methods
                    .iter()
                    .any(|(_, name)| aliases.iter().any(|alias| matches_alias(alias, name)))
                {
                    file.is_support = false;
                }
            }
        }
    }
}
