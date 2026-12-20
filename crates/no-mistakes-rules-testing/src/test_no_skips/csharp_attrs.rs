use tree_sitter::Node;

pub(super) fn has_skip_arg(attr: Node<'_>, source: &str, target: &str) -> bool {
    let is_xunit = matches!(
        target,
        "Fact"
            | "Xunit.Fact"
            | "Theory"
            | "Xunit.Theory"
            | "InlineData"
            | "Xunit.InlineData"
            | "MemberData"
            | "Xunit.MemberData"
            | "ClassData"
            | "Xunit.ClassData"
    );
    let is_nunit_case = matches!(
        target,
        "TestCase"
            | "NUnit.Framework.TestCase"
            | "TestCaseSource"
            | "NUnit.Framework.TestCaseSource"
    );
    if !is_xunit && !is_nunit_case {
        return false;
    }
    let mut cursor = attr.walk();
    let Some(args) = attr
        .named_children(&mut cursor)
        .find(|n| n.kind() == "attribute_argument_list")
    else {
        return false;
    };
    let mut ac = args.walk();
    let matched = args.named_children(&mut ac).any(|arg| {
        let name = arg
            .child_by_field_name("name")
            .and_then(|n| source.get(n.byte_range()))
            .map(str::trim);
        matches!(name, Some("Skip"))
            && is_xunit
            && !arg
                .named_children(&mut arg.walk())
                .any(|value| value.kind() == "null_literal")
            || matches!(name, Some("Ignore" | "IgnoreReason")) && is_nunit_case
    });
    matched
}

pub(super) fn is_test_attr(t: &str) -> bool {
    matches!(
        t,
        "Fact"
            | "Xunit.Fact"
            | "Theory"
            | "Xunit.Theory"
            | "Test"
            | "NUnit.Framework.Test"
            | "TestCase"
            | "NUnit.Framework.TestCase"
            | "TestCaseSource"
            | "NUnit.Framework.TestCaseSource"
            | "TestMethod"
            | "STATestMethod"
            | "DataTestMethod"
            | "Microsoft.VisualStudio.TestTools.UnitTesting.TestMethod"
            | "Microsoft.VisualStudio.TestTools.UnitTesting.STATestMethod"
            | "Microsoft.VisualStudio.TestTools.UnitTesting.DataTestMethod"
    )
}

pub(super) fn is_ignore_attr(t: &str) -> bool {
    matches!(
        t,
        "Ignore"
            | "Explicit"
            | "NUnit.Framework.Ignore"
            | "NUnit.Framework.Explicit"
            | "Microsoft.VisualStudio.TestTools.UnitTesting.Ignore"
    )
}
