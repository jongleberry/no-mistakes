use super::super::{csharp, swift};

#[test]
fn csharp_pragma_and_suppress_message_branches() {
    let (items, err) = csharp::collect_selected(
        r#"
using System.Diagnostics.CodeAnalysis;
using MyAlias = System.Diagnostics.CodeAnalysis;
using Bad = Custom.Attrs;
using static System.Math;

public class Sample {
#pragma warning disable CA1001 /* inline */, CA1822, CA1001 // tail
#pragma warning disableCA1001
#pragma warning restore CA1001
#pragma checksum "file.cs" "{}" "00"
    [SuppressMessage("Design", "CA1001:Title", Justification = "ok")]
    [MyAlias.SuppressMessageAttribute("Design", "CA2000")]
    [System.Diagnostics.CodeAnalysis.SuppressMessage("Design", ("CA3000"))]
    [System.Diagnostics.CodeAnalysis.SuppressMessage("Design", """CA4000""")]
    [System.Diagnostics.CodeAnalysis.SuppressMessage("Design", "CA5000\n")]
    [SuppressMessage(category: "Design", checkId: @"CA""6000")]
    [SuppressMessage(Justification = "ignored", category = "Design")]
    [Bad.SuppressMessage("Design", "CA7000")]
    [Custom.SuppressMessage("Design", "CA8000")]
    public void Ok() {}
}
"#,
        true,
    );
    assert!(
        err.as_deref()
            .is_some_and(|m| m.contains("SuppressMessage checkId must be a static string literal")),
        "{err:?}"
    );
    let summary: Vec<(&str, Vec<&str>, usize)> = items
        .iter()
        .map(|s| {
            (
                s.directive.as_str(),
                s.rules.iter().map(String::as_str).collect(),
                s.line,
            )
        })
        .collect();
    assert_eq!(
        summary,
        vec![
            ("#pragma warning disable", vec!["CA1001", "CA1822"], 8),
            ("SuppressMessage", vec!["CA1001"], 12),
            ("SuppressMessage", vec!["CA2000"], 13),
            ("SuppressMessage", vec!["CA3000"], 14),
            ("SuppressMessage", vec!["CA4000"], 15),
            ("SuppressMessage", vec!["CA5000"], 16),
            ("SuppressMessage", vec!["CA\"6000"], 17),
        ]
    );
}

#[test]
fn csharp_empty_and_escaped_and_broken_check_id_fail_closed() {
    let (items, err) = csharp::collect_selected(
        r#"
using System.Diagnostics.CodeAnalysis;
public class Bad {
    [SuppressMessage("Design", "")]
    [SuppressMessage("Design", "CA\u1001")]
    [SuppressMessage("Design", "a\"b\'c\\d\re\tf\0")]
    [SuppressMessage("Design", """
    ")]
    public void Run() {}
}
"#,
        true,
    );
    assert_eq!(items.len(), 1, "{items:?}");
    let err = err.expect("must fail closed");
    assert!(err.contains("checkId is empty"), "{err}");
    assert!(err.contains("static string literal"), "{err}");
}

#[test]
fn csharp_property_assignment_does_not_shift_constructor_position() {
    let (items, err) = csharp::collect_selected(
        r#"
using System = Custom.FakeSystem;
public class Sample {
    [global :: System . Diagnostics . CodeAnalysis . SuppressMessage("Design", "CA1001")]
    [global::System.Diagnostics.CodeAnalysis.SuppressMessage(Justification = "Design", "CA1001")]
    public void Run() {}
}
"#,
        true,
    );
    assert_eq!(items.len(), 1, "{items:?}");
    assert_eq!(items[0].line, 4);
    assert_eq!(items[0].rules, vec!["CA1001"]);
    assert!(
        err.as_deref()
            .is_some_and(|m| m.contains("line 5: SuppressMessage checkId must be a static string literal")),
        "{err:?}"
    );
}

#[test]
fn swift_directives_block_comments_and_reasons() {
    let (items, err) = swift::collect(
        r#"
// swiftlint:disable force_cast line_length - reason
// swiftlint:disable:this force_unwrapping -- reason
// swiftlint:disable:next force_cast // inline note
// swiftlint:disable:previous trailing_whitespace
/* swiftlint:disable:next force_cast */
/*
 * swiftlint:disable force_try
 * prose swiftlint:disable force_cast
 */
// swiftlint:disable all
// swiftlint:disable
// swiftlint:enable force_cast
// swiftlint:disable:unknown force_cast
let s = "// swiftlint:disable force_cast"
"#,
    );
    assert!(err.is_none(), "{err:?}");
    let summary: Vec<(&str, Vec<&str>, usize)> = items
        .iter()
        .map(|s| {
            (
                s.directive.as_str(),
                s.rules.iter().map(String::as_str).collect(),
                s.line,
            )
        })
        .collect();
    assert_eq!(
        summary,
        vec![
            ("swiftlint:disable", vec!["force_cast", "line_length"], 2),
            ("swiftlint:disable:this", vec!["force_unwrapping"], 3),
            ("swiftlint:disable:next", vec!["force_cast"], 4),
            (
                "swiftlint:disable:previous",
                vec!["trailing_whitespace"],
                5
            ),
            ("swiftlint:disable:next", vec!["force_cast"], 6),
            ("swiftlint:disable", vec!["force_try"], 8),
            ("swiftlint:disable", vec!["all"], 11),
            ("swiftlint:disable", vec![], 12),
        ]
    );
}
