use super::{csharp, first_executable_changed_line};
use crate::codebase::ts_source::{FileInventory, SourceStore};
use std::collections::BTreeSet;
use std::path::PathBuf;
use std::sync::Arc;

fn spans(source: &str) -> Option<Vec<(u32, u32)>> {
    csharp::executable_spans(source).map(|(_, spans)| spans)
}

#[test]
fn csharp_extensions_and_primary_constructor_base_calls() {
    assert_eq!(spans("public class PlainOnly : IMarker {}"), Some(Vec::new()));
    assert_eq!(
        spans("public record Rec(string Raw) : Base(int.Parse(Raw));\n"),
        Some(vec![(1, 1)])
    );
    let derived = concat!(
        "public class Derived(string raw) : Base(\n", // 1
        "    int.Parse(raw))\n",                      // 2
        "{}\n",                                       // 3
    );
    assert_eq!(spans(derived), Some(vec![(1, 2)]));
    assert_eq!(
        csharp::first_executable_line(derived, &BTreeSet::from([2])),
        Some(Some(2))
    );

    let ext = concat!(
        "public static class Ext {\n",                 // 1
        "    extension(string s) {\n",                 // 2
        "        public int Doubled() => s.Length;\n", // 3
        "    }\n",                                     // 4
        "}\n",                                         // 5
    );
    assert_eq!(spans(ext), Some(vec![(3, 3)]));
}

#[test]
fn csharp_conditional_bodies_and_attributes() {
    let conditional_method = concat!(
        "public class C {\n",          // 1
        "    public C(int x)\n",       // 2
        "        : base(x)\n",         // 3 (constructor initializer)
        "    #if DEBUG\n",             // 4
        "        { }\n",               // 5
        "    #endif\n",                // 6
        "    public int Get()\n",      // 7
        "    #if DEBUG\n",             // 8
        "        { return 1; }\n",     // 9
        "    #else\n",                 // 10
        "        => 2;\n",             // 11
        "    #endif\n",                // 12
        "    public int P {\n",        // 13
        "        set\n",               // 14
        "        #if DEBUG\n",         // 15
        "            { _ = value; }\n", // 16
        "        #else\n",             // 17
        "            => _ = value;\n", // 18
        "        #endif\n",            // 19
        "    }\n",                     // 20
        "}\n",                         // 21
    );
    assert_eq!(
        spans(conditional_method),
        Some(vec![(3, 3), (5, 5), (9, 9), (11, 11), (16, 16), (18, 18)])
    );
    assert_eq!(
        csharp::first_executable_line(
            conditional_method,
            &BTreeSet::from([2, 4, 6, 7, 8, 10, 12, 14, 15, 17, 19])
        ),
        Some(None)
    );
    assert_eq!(
        csharp::first_executable_line(conditional_method, &BTreeSet::from([3])),
        Some(Some(3))
    );
    assert_eq!(
        csharp::first_executable_line(conditional_method, &BTreeSet::from([11])),
        Some(Some(11))
    );

    let attributed = concat!(
        "public class A {\n",                                // 1
        "    #if DEBUG\n",                                   // 2
        "    [Obsolete(\"conditional\")]\n",                // 3
        "    #endif\n",                                      // 4
        "    public void M(\n",                              // 5
        "        [System.Runtime.InteropServices.In]\n",     // 6
        "        int value) {}\n",                           // 7
        "}\n",                                               // 8
    );
    assert_eq!(spans(attributed), Some(vec![(5, 7)]));
    assert_eq!(
        csharp::first_executable_line(attributed, &BTreeSet::from([2, 3, 4, 6])),
        Some(None)
    );
    assert_eq!(
        csharp::first_executable_line(attributed, &BTreeSet::from([5])),
        Some(Some(5))
    );

    let root = crate::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/rules/coverage-patch/fixture/native-declaration-only-patch"),
    );
    let files = crate::codebase::ts_source::discover_files(&root, &[]);
    let sources = SourceStore::new(Arc::new(FileInventory::from_paths(&files)));
    assert_eq!(
        first_executable_changed_line(&root, "src/Uncovered.cs", &BTreeSet::from([4]), 1, &sources),
        Some(4)
    );
}
