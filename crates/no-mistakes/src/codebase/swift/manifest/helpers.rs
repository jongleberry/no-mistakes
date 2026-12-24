use super::constants::read_declaration;
use std::collections::HashMap;
use tree_sitter::Node;

/// A top-level function that only returns targets.
pub(super) struct Helper<'t> {
    pub(super) parameters: Vec<Parameter<'t>>,
    /// `let` constants before the result, in order.
    pub(super) locals: Vec<(&'t str, Node<'t>)>,
    pub(super) result: Node<'t>,
}

pub(super) struct Parameter<'t> {
    label: Option<&'t str>,
    pub(super) name: &'t str,
    default: Option<Node<'t>>,
}

/// The value of one parameter in a call.
pub(super) enum Argument<'t> {
    Passed(Node<'t>),
    Default(Node<'t>),
}

/// Every top-level function whose return type is `Target` or a list of them.
#[derive(Default)]
pub(super) struct Helpers<'t> {
    /// `None` when the body or the parameters have a form that is not read, or
    /// when the name has several declarations.
    by_name: HashMap<&'t str, Option<Helper<'t>>>,
    pub(super) declarations: Vec<(&'t str, Node<'t>)>,
}

impl<'t> Helpers<'t> {
    pub(super) fn read(root: Node<'t>, source: &'t str) -> Self {
        let mut helpers = Self::default();
        let mut cursor = root.walk();
        for declaration in root.named_children(&mut cursor) {
            let is_function = declaration.kind() == "function_declaration";
            let Some(name) = declaration
                .child_by_field_name("name")
                .filter(|_| is_function)
            else {
                continue;
            };
            let returned: String = return_type(declaration, source)
                .split_whitespace()
                .collect();
            if !is_target_type(&returned) {
                continue;
            }
            let name = &source[name.byte_range()];
            helpers.declarations.push((name, declaration));
            helpers
                .by_name
                .entry(name)
                .and_modify(|known| *known = None)
                .or_insert_with(|| read_helper(declaration, source));
        }
        helpers
    }

    pub(super) fn contains(&self, name: &str) -> bool {
        self.by_name.contains_key(name)
    }

    pub(super) fn get(&self, name: &str) -> Option<&Helper<'t>> {
        self.by_name.get(name)?.as_ref()
    }
}

/// Source text between `->` and the body.
pub(super) fn return_type<'s>(declaration: Node<'_>, source: &'s str) -> &'s str {
    let mut cursor = declaration.walk();
    let arrow = declaration
        .children(&mut cursor)
        .find(|child| child.kind() == "->");
    let body = declaration.child_by_field_name("body");
    match (arrow, body) {
        (Some(arrow), Some(body)) => &source[arrow.end_byte()..body.start_byte()],
        _ => "",
    }
}

/// Whether a type without spaces is `Target` or a list of them.
pub(super) fn is_target_type(returned: &str) -> bool {
    let item = returned
        .strip_prefix('[')
        .and_then(|list| list.strip_suffix(']'))
        .or_else(|| returned.strip_prefix("Array<")?.strip_suffix('>'))
        .unwrap_or(returned);
    item.strip_prefix("PackageDescription.").unwrap_or(item) == "Target"
}

fn read_helper<'t>(declaration: Node<'t>, source: &'t str) -> Option<Helper<'t>> {
    let parameters = read_parameters(declaration, source)?;
    let body = declaration.child_by_field_name("body")?;
    let mut cursor = body.walk();
    let block = body
        .named_children(&mut cursor)
        .find(|child| child.kind() == "statements")?;
    let mut cursor = block.walk();
    let mut statements: Vec<_> = block
        .named_children(&mut cursor)
        .filter(|statement| !statement.is_extra())
        .collect();
    let last = statements.pop()?;
    let mut locals = Vec::new();
    for statement in statements {
        let declaration = read_declaration(statement, source).filter(|found| found.is_let)?;
        for (name, value) in declaration.bindings {
            locals.push((&source[name.byte_range()], value?));
        }
    }
    let result = match last.kind() {
        "control_transfer_statement" => last.child_by_field_name("result")?,
        _ => last,
    };
    Some(Helper {
        parameters,
        locals,
        result,
    })
}

fn read_parameters<'t>(declaration: Node<'t>, source: &'t str) -> Option<Vec<Parameter<'t>>> {
    let mut parameters: Vec<Parameter<'t>> = Vec::new();
    let mut cursor = declaration.walk();
    for (index, child) in (0..).zip(declaration.children(&mut cursor)) {
        if declaration.field_name_for_child(index) == Some("default_value") {
            parameters.last_mut()?.default = Some(child);
        } else if child.kind() == "parameter" {
            // `names: String...` takes any number of arguments.
            if source[child.byte_range()].ends_with("...") {
                return None;
            }
            let name = &source[child.child_by_field_name("name")?.byte_range()];
            let label = child
                .child_by_field_name("external_name")
                .map_or(name, |label| &source[label.byte_range()]);
            parameters.push(Parameter {
                label: (label != "_").then_some(label),
                name,
                default: None,
            });
        }
    }
    Some(parameters)
}

impl<'t> Helper<'t> {
    /// The value of each parameter, or `None` when the call does not match them.
    pub(super) fn arguments(&self, call: Node<'t>, source: &str) -> Option<Vec<Argument<'t>>> {
        let suffix = call.named_child(call.named_child_count().checked_sub(1)? as u32)?;
        // A trailing closure is a second child.
        let list = suffix
            .named_child(0)
            .filter(|list| suffix.named_child_count() == 1 && list.kind() == "value_arguments")?;
        let mut cursor = list.walk();
        let mut passed = list
            .named_children(&mut cursor)
            .filter(|argument| !argument.is_extra())
            .peekable();
        let mut values = Vec::new();
        for parameter in &self.parameters {
            let label = |argument: &Node<'t>| {
                let name = argument.child_by_field_name("name")?;
                Some(&source[name.byte_range()])
            };
            let matching = passed.next_if(|argument| label(argument) == parameter.label);
            values.push(match matching {
                Some(argument) => Argument::Passed(argument.child_by_field_name("value")?),
                None => Argument::Default(parameter.default?),
            });
        }
        passed.next().is_none().then_some(values)
    }
}
