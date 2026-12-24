use super::super::extract::TestBody;
use super::{push_block_body, CsharpUsings};
use tree_sitter::Node;

pub(super) fn collect(source: &str) -> Result<Vec<TestBody>, String> {
    let conditional = no_mistakes_csharp::analyze(source);
    let tree = no_mistakes_csharp::parse_conditional(&conditional)
        .ok_or_else(|| "failed to parse C# file".to_string())?;
    if tree.root_node().has_error() {
        return Err("incomplete or invalid C# syntax tree".to_string());
    }
    let mut usings = CsharpUsings::default();
    let mut tests = Vec::new();
    walk(
        tree.root_node(),
        source,
        &conditional,
        &mut usings,
        None,
        &mut tests,
    );
    Ok(tests)
}

fn walk(
    node: Node<'_>,
    source: &str,
    conditional: &no_mistakes_csharp::ConditionalSource<'_>,
    usings: &mut CsharpUsings,
    suite: Option<u32>,
    out: &mut Vec<TestBody>,
) {
    let mark = usings.enter_if_scope(node, source, conditional);
    match node.kind() {
        "class_declaration" => {
            let class_suite = Some(node.start_byte() as u32);
            let mut cursor = node.walk();
            for child in node.named_children(&mut cursor) {
                walk(child, source, conditional, usings, class_suite, out);
            }
        }
        "method_declaration" => {
            if is_non_parameterized_cs_test(node, source, usings) {
                push_block_body(node, source, suite, out);
            }
        }
        _ => {
            let mut cursor = node.walk();
            for child in node.named_children(&mut cursor) {
                walk(child, source, conditional, usings, suite, out);
            }
        }
    }
    usings.leave_if_scope(mark);
}

fn is_non_parameterized_cs_test(node: Node<'_>, source: &str, usings: &CsharpUsings) -> bool {
    let mut is_test = false;
    let mut parameterized = false;
    let mut cursor = node.walk();
    for list in node
        .named_children(&mut cursor)
        .filter(|n| n.kind() == "attribute_list")
    {
        let mut inner = list.walk();
        for attr in list
            .named_children(&mut inner)
            .filter(|n| n.kind() == "attribute")
        {
            let Some(raw) = attr
                .child_by_field_name("name")
                .and_then(|n| source.get(n.byte_range()))
            else {
                continue;
            };
            for target in usings.resolve_attr(raw) {
                match target.as_str() {
                    "Fact" | "Xunit.Fact" => is_test = true,
                    "Test" | "NUnit.Framework.Test" => is_test = true,
                    "TestMethod"
                    | "STATestMethod"
                    | "Microsoft.VisualStudio.TestTools.UnitTesting.TestMethod"
                    | "Microsoft.VisualStudio.TestTools.UnitTesting.STATestMethod" => {
                        is_test = true;
                    }
                    "Theory"
                    | "Xunit.Theory"
                    | "InlineData"
                    | "Xunit.InlineData"
                    | "MemberData"
                    | "Xunit.MemberData"
                    | "ClassData"
                    | "Xunit.ClassData"
                    | "TestCase"
                    | "NUnit.Framework.TestCase"
                    | "TestCaseSource"
                    | "NUnit.Framework.TestCaseSource"
                    | "NUnit.Framework.Theory"
                    | "DataTestMethod"
                    | "Microsoft.VisualStudio.TestTools.UnitTesting.DataTestMethod"
                    | "DataRow"
                    | "Microsoft.VisualStudio.TestTools.UnitTesting.DataRow"
                    | "DynamicData"
                    | "Microsoft.VisualStudio.TestTools.UnitTesting.DynamicData" => {
                        parameterized = true;
                    }
                    _ => {}
                }
            }
        }
    }
    is_test && !parameterized
}
