use super::{csharp, first_executable_changed_line};
use crate::codebase::ts_source::{FileInventory, SourceStore};
use std::collections::BTreeSet;
use std::path::PathBuf;
use std::sync::Arc;

fn spans(source: &str) -> Option<Vec<(u32, u32)>> {
    csharp::executable_spans(source).map(|(_, spans)| spans)
}

#[test]
fn csharp_declaration_only_constructs_have_no_executable_spans() {
    let source = r#"
#nullable enable
#region Declarations
using System;
extern alias CoreAlias;

[assembly: System.CLSCompliant(true)]

namespace Example.Contracts;

/// <summary>Moderation kind.</summary>
public enum PersonalModerationCaseKind
{
    Report,
    Appeal,
}

public delegate void ModerationHandler(int id);

public interface IModerationService
{
    string Name { get; }
    int Compute(int x);
}

public abstract record ModerationRecord(string Id)
{
    public const int Version = 1;
    private int _raw;
    public event Action? Changed;
    public string Status { get; init; }
    public abstract int Run();
    public static extern int Native();
#if DEBUG
    public int DebugOnly { get; set; }
#endif
}

namespace Block.Scope
{
    public struct Pair
    {
        public int Left { get; set; }
        public int Right { get; set; }
    }
}
#endregion
"#;
    assert_eq!(spans(source), Some(Vec::new()));
    assert_eq!(
        csharp::first_executable_line(source, &BTreeSet::from([1, 11, 27])),
        Some(None)
    );
}

#[test]
fn csharp_executable_constructs_and_multiline_comments() {
    let source = concat!(
        "namespace Example;\n",                                // 1
        "public class Worker {\n",                             // 2
        "    private readonly int _seed = 7;\n",               // 3
        "    [Obsolete]\n",                                    // 4
        "    public Worker(int x) : base() {}\n",              // 5
        "    public int Compute(\n",                           // 6
        "        // signature comment\n",                      // 7
        "\n",                                                  // 8
        "        int value)\n",                                // 9
        "    {\n",                                             // 10
        "        /* multiline\n",                              // 11
        "           comment */\n",                             // 12
        "        var text = @\"\n",                            // 13
        "// verbatim content\n",                               // 14
        "\";\n",                                               // 15
        "        return value + _seed; // trailing\n",         // 16
        "    }\n",                                             // 17
        "    public int Arrow() => 1;\n",                      // 18
        "    public int Prop => _seed;\n",                     // 19
        "    public int AutoInit { get; set; } = 3;\n",        // 20
        "    public int BodyProp {\n",                         // 21
        "        get;\n",                                      // 22
        "        set { _ = value; }\n",                        // 23
        "    }\n",                                             // 24
        "    public int this[int i] => i;\n",                  // 25
        "    public event Action? Hook {\n",                   // 26
        "        add { }\n",                                   // 27
        "        remove { }\n",                                // 28
        "    }\n",                                             // 29
        "}\n",                                                 // 30
    );
    assert_eq!(
        spans(source),
        Some(vec![
            (3, 3),
            (5, 5),
            (6, 17),
            (18, 18),
            (19, 19),
            (20, 20),
            (23, 23),
            (25, 25),
            (27, 27),
            (28, 28),
        ])
    );
    assert_eq!(
        csharp::first_executable_line(source, &BTreeSet::from([4, 7, 8, 11, 12, 22])),
        Some(None)
    );
    assert_eq!(
        csharp::first_executable_line(source, &BTreeSet::from([7, 14, 16])),
        Some(Some(14))
    );
    assert_eq!(
        csharp::first_executable_line(source, &BTreeSet::from([16])),
        Some(Some(16))
    );
    assert_eq!(spans("public class Broken {"), None);
    assert_eq!(spans("System.Console.WriteLine(1);\n"), Some(vec![(1, 1)]));

    let root = crate::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/rules/coverage-patch/fixture/native-declaration-only-patch"),
    );
    let files = crate::codebase::ts_source::discover_files(&root, &[]);
    let sources = SourceStore::new(Arc::new(FileInventory::from_paths(&files)));
    assert_eq!(
        first_executable_changed_line(
            &root,
            "src/CaseKind.cs",
            &BTreeSet::from([1, 3, 5]),
            1,
            &sources,
        ),
        None
    );
    assert_eq!(
        first_executable_changed_line(
            &root,
            "src/Uncovered.cs",
            &BTreeSet::from([5]),
            1,
            &sources,
        ),
        Some(5)
    );
}
