use super::types::{AttributeAliases, SimpleAttribute};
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
    let mut uses = Vec::new();
    let mut stack = vec![tree.root_node()];
    while let Some(node) = stack.pop() {
        match node.kind() {
            "using_directive" => {
                if let Some((alias, target)) = using_alias(node, source) {
                    if node.child(0).is_some_and(|token| token.kind() == "global") {
                        aliases.globals.push((alias.to_owned(), target));
                    } else if let Some(scope) = node.parent() {
                        local.push((scope.byte_range(), alias, target));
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
                    let method = node
                        .parent()
                        .and_then(|list| list.parent())
                        .is_some_and(|owner| owner.kind() == "method_declaration");
                    if name.kind() == "identifier" {
                        uses.push((
                            node.start_byte(),
                            SimpleAttribute {
                                name: normalized,
                                verbatim: source[name.byte_range()].starts_with('@'),
                                method,
                            },
                        ));
                    } else {
                        has_xunit |= is_xunit_test_attribute(&normalized);
                        is_support &= !(method && is_test_method_attribute(&normalized));
                    }
                }
            }
            _ => {}
        }
        let mut cursor = node.walk();
        stack.extend(node.named_children(&mut cursor));
    }
    // Prefer the innermost local binding over project-wide imports.
    for (offset, usage) in uses {
        let binding = local
            .iter()
            .filter(|(scope, alias, _)| scope.contains(&offset) && usage.matches(alias))
            .min_by_key(|(scope, alias, _)| (scope.len(), *alias != usage.name));
        if let Some((_, _, target)) = binding {
            has_xunit |= is_xunit_test_attribute(target);
            is_support &= !usage.could_be_test(target);
        } else {
            aliases.pending.push(usage);
        }
    }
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

impl SimpleAttribute {
    // A non-attribute alias (e.g. Fact = System.String) cannot rule out
    // the ordinary spelling's implicit FactAttribute lookup.
    fn could_be_test(&self, target: &str) -> bool {
        self.method
            && (is_test_method_attribute(target)
                || (!self.verbatim
                    && !target.ends_with("Attribute")
                    && is_test_method_attribute(&self.name)))
    }

    // A verbatim attribute binds only its exact name, never the implicit suffix.
    fn matches(&self, alias: &str) -> bool {
        alias == self.name
            || (!self.verbatim && alias.strip_suffix("Attribute") == Some(&self.name))
    }
}

fn is_xunit_test_attribute(name: &str) -> bool {
    let simple = name
        .strip_prefix("global::Xunit.")
        .or_else(|| name.strip_prefix("Xunit."))
        .unwrap_or(name);
    matches!(
        simple,
        "Fact" | "Theory" | "FactAttribute" | "TheoryAttribute"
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
    // Linked sources can run in any compiling project. Keep pending names
    // available for every membership and only ever clear the support flag.
    for paths in facts.files_by_project.values() {
        let globals: Vec<_> = paths
            .iter()
            .filter_map(|path| facts.files.get(path))
            .flat_map(|file| file.aliases.globals.iter().cloned())
            .collect();
        for path in paths {
            if let Some(file) = facts.files.get_mut(path) {
                resolve_pending(file, &globals);
            }
        }
    }
}

pub(super) fn resolve_pending(file: &mut super::DotnetFileFacts, globals: &[(String, String)]) {
    for usage in &file.aliases.pending {
        let name = globals
            .iter()
            .filter(|(alias, _)| usage.matches(alias))
            .min_by_key(|(alias, _)| *alias != usage.name)
            .map_or(&usage.name, |(_, target)| target);
        file.has_xunit_tests |= is_xunit_test_attribute(name);
        file.is_support &= !usage.could_be_test(name);
    }
}
