use super::Suppression;
use no_mistakes_rules_testing::test_no_duplicate_bodies::native::CsharpUsings;
use tree_sitter::{Node, Parser};

mod strings;
use strings::{parse_pragma, string_literal_value};

const TARGET: &str = "System.Diagnostics.CodeAnalysis.SuppressMessage";

pub(super) fn is_csharp_source(path: &std::path::Path) -> bool {
    path.extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|ext| ext.eq_ignore_ascii_case("cs"))
}

pub(super) fn collect_selected(
    source: &str,
    attributes: bool,
) -> (Vec<Suppression>, Option<String>) {
    let mut parser = Parser::new();
    parser
        .set_language(&tree_sitter_c_sharp::LANGUAGE.into())
        .expect("compatible C# grammar");
    let Some(tree) = parser.parse(source, None) else {
        return (Vec::new(), Some("failed to parse C# file".to_string()));
    };
    let mut errors = Vec::new();
    if tree.root_node().has_error() {
        errors.push("incomplete or invalid C# syntax tree".to_string());
    }
    let mut usings = CsharpUsings::default();
    let mut out = Vec::new();
    walk(
        tree.root_node(),
        source,
        attributes,
        &mut usings,
        &mut out,
        &mut errors,
    );
    out.sort_by(|left, right| (left.line, &left.directive).cmp(&(right.line, &right.directive)));
    let error = (!errors.is_empty()).then(|| errors.join("; "));
    (out, error)
}

fn walk(
    node: Node<'_>,
    source: &str,
    attributes: bool,
    usings: &mut CsharpUsings,
    out: &mut Vec<Suppression>,
    errors: &mut Vec<String>,
) {
    let scoped = matches!(
        node.kind(),
        "compilation_unit" | "file_scoped_namespace_declaration" | "namespace_declaration"
    );
    let mark = scoped.then(|| usings.enter_scope(node, source));
    match node.kind() {
        "preproc_pragma" => {
            if let Some(item) = parse_pragma(node, source) {
                out.push(item);
            }
        }
        "using_directive"
            if attributes
                && node.child_by_field_name("name").is_some()
                && node.child(0).is_some_and(|n| n.kind() == "global") =>
        {
            if let Some(target) = node
                .named_children(&mut node.walk())
                .filter(|n| !n.is_extra())
                .last()
            {
                if usings
                    .resolve_attr(&source[target.byte_range()])
                    .iter()
                    .any(|s| s == TARGET)
                {
                    errors.push(format!(
                        "line {}: cannot resolve global SuppressMessage alias across files",
                        node.start_position().row + 1
                    ));
                }
            }
        }
        "attribute" if attributes => {
            if let Some(item) = parse_attribute(node, source, usings, errors) {
                out.push(item);
            }
        }
        _ => {}
    }
    let mut cursor = node.walk();
    for child in node.named_children(&mut cursor) {
        walk(child, source, attributes, usings, out, errors);
    }
    if let Some(mark) = mark {
        usings.leave_scope(mark);
    }
}

fn parse_attribute(
    node: Node<'_>,
    source: &str,
    usings: &CsharpUsings,
    errors: &mut Vec<String>,
) -> Option<Suppression> {
    let name = node
        .child_by_field_name("name")
        .and_then(|n| source.get(n.byte_range()))?;
    if !usings
        .resolve_attr(name)
        .iter()
        .any(|target| target == TARGET)
    {
        return None;
    }
    let line = node.start_position().row + 1;
    let Some(value) =
        extract_check_id_expr(node, source).and_then(|expr| string_literal_value(expr, source))
    else {
        errors.push(format!(
            "line {line}: SuppressMessage checkId must be a static string literal"
        ));
        return None;
    };
    let rule_id = value.split(':').next().unwrap_or("").trim();
    if rule_id.is_empty() {
        errors.push(format!("line {line}: SuppressMessage checkId is empty"));
        return None;
    }
    Some(Suppression {
        directive: "SuppressMessage".to_string(),
        rules: vec![rule_id.to_string()],
        oxlint_rules: Vec::new(),
        line,
    })
}

fn extract_check_id_expr<'a>(node: Node<'a>, source: &str) -> Option<Node<'a>> {
    let mut cursor = node.walk();
    let args = node
        .named_children(&mut cursor)
        .find(|child| child.kind() == "attribute_argument_list")?;
    let mut arg_cursor = args.walk();
    let mut ctor_index = 0usize;
    let mut positional_check_id = None;
    for arg in args
        .named_children(&mut arg_cursor)
        .filter(|child| child.kind() == "attribute_argument")
    {
        if let Some(name_node) = arg.child_by_field_name("name") {
            let raw_name = source.get(name_node.byte_range()).unwrap_or("").trim();
            let arg_name = raw_name.strip_prefix('@').unwrap_or(raw_name);
            let mut inner = arg.walk();
            let is_colon = arg.children(&mut inner).any(|c| c.kind() == ":");
            if is_colon {
                if arg_name == "checkId" {
                    return arg.named_children(&mut arg.walk()).last();
                }
                ctor_index += 1;
                continue;
            }
            // Property assignment (`Name = expr`) is not a constructor argument.
            continue;
        }
        if let Some(expr) = arg.named_child(0) {
            if ctor_index == 1 {
                positional_check_id = Some(expr);
            }
            ctor_index += 1;
        }
    }
    positional_check_id
}
