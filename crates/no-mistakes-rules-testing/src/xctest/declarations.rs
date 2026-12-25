use tree_sitter::Node;

/// What one Swift file declares, kept after its syntax tree is gone.
#[derive(Default)]
pub struct FileTypes {
    pub(super) declared: Vec<(String, Subject)>,
    pub(super) imports_xctest: bool,
}

#[derive(Clone)]
pub(super) enum Subject {
    /// A class or a type alias, with the only name that can be its superclass.
    Inherits(String),
    Extends,
    /// A type that cannot be a test class: no superclass, or not a class.
    Other,
}

/// The type or extension that holds a method.
#[derive(Clone)]
pub(crate) struct Owner {
    pub(crate) name: String,
    pub(crate) line: usize,
    pub(super) subject: Subject,
}

impl Owner {
    pub(crate) fn read(node: Node<'_>, source: &str) -> Self {
        let subject = match field(node, "declaration_kind", source) {
            "extension" => Subject::Extends,
            // Swift requires the superclass to be the first inherited type.
            "class" => superclass(node, source).map_or(Subject::Other, Subject::Inherits),
            _ => Subject::Other,
        };
        Self {
            name: type_name(field(node, "name", source)),
            line: node.start_position().row + 1,
            subject,
        }
    }

    pub(crate) fn is_extension(&self) -> bool {
        matches!(self.subject, Subject::Extends)
    }
}

impl FileTypes {
    pub(crate) fn read(root: Node<'_>, source: &str) -> Self {
        let mut types = Self::default();
        let mut stack = vec![root];
        while let Some(node) = stack.pop() {
            match node.kind() {
                "function_declaration" => continue,
                "import_declaration" => {
                    types.imports_xctest |= text(node, source)
                        .split(|c: char| !c.is_alphanumeric())
                        .any(|word| word == "XCTest");
                }
                "class_declaration" => {
                    let owner = Owner::read(node, source);
                    if !owner.is_extension() {
                        types.declared.push((owner.name, owner.subject));
                    }
                }
                "protocol_declaration" => {
                    let name = type_name(field(node, "name", source));
                    types.declared.push((name, Subject::Other));
                }
                "typealias_declaration" => {
                    let name = type_name(field(node, "name", source));
                    let value = type_name(field(node, "value", source));
                    types.declared.push((name, Subject::Inherits(value)));
                }
                _ => {}
            }
            let mut cursor = node.walk();
            stack.extend(node.named_children(&mut cursor));
        }
        types
    }
}

fn superclass(node: Node<'_>, source: &str) -> Option<String> {
    let mut cursor = node.walk();
    let first = node
        .named_children(&mut cursor)
        .find(|child| child.kind() == "inheritance_specifier")?;
    Some(type_name(field(first, "inherits_from", source)))
}

/// `Module.Base<Item>` without its type arguments.
fn type_name(written: &str) -> String {
    let name = written.split('<').next().unwrap_or(written);
    name.replace('`', "").trim().to_string()
}

fn field<'a>(node: Node<'_>, name: &str, source: &'a str) -> &'a str {
    node.child_by_field_name(name)
        .map_or("", |child| text(child, source))
}

fn text<'a>(node: Node<'_>, source: &'a str) -> &'a str {
    source.get(node.byte_range()).unwrap_or("")
}
