use super::{first_executable_changed_line, swift};
use crate::codebase::ts_source::{FileInventory, SourceStore};
use std::collections::BTreeSet;
use std::path::PathBuf;
use std::sync::Arc;

fn spans(source: &str) -> Option<Vec<(u32, u32)>> {
    swift::executable_spans(source).map(|(_, spans)| spans)
}

#[test]
fn swift_declaration_only_constructs_have_no_executable_spans() {
    let source = r#"
// Leading comment
/* Block
   comment */
import Foundation

public typealias RequestID = String

public protocol ClientContract: Sendable {
    associatedtype Output
    var id: String { get }
    func fetch(id: RequestID) async throws -> Output
}

public enum ModerationState: String, Sendable {
    case pending
    case resolved(reason: String)
}

public struct PayloadDTO: Codable {
    public let id: String
    public var note: String?
#if os(macOS)
    public let platformFlag: Bool
#endif
}

extension PayloadDTO: Equatable {}
"#;
    assert_eq!(spans(source), Some(Vec::new()));
    assert_eq!(
        swift::first_executable_line(source, &BTreeSet::from([5, 9, 15, 21])),
        Some(None)
    );
}

#[test]
fn swift_executable_constructs_and_multiline_comments() {
    let source = concat!(
        "public struct Worker {\n",                           // 1
        "    public let seed: Int = 7\n",                     // 2
        "    public var doubled: Int {\n",                    // 3
        "        seed * 2\n",                                 // 4
        "    }\n",                                            // 5
        "    public var observed: Int {\n",                   // 6
        "        didSet { _ = observed }\n",                  // 7
        "    }\n",                                            // 8
        "    public init() {}\n",                             // 9
        "    @discardableResult\n",                           // 10
        "    public func compute(\n",                         // 11
        "        // signature comment\n",                     // 12
        "\n",                                                 // 13
        "        value: Int\n",                               // 14
        "    ) -> Int {\n",                                   // 15
        "        /* multiline\n",                             // 16
        "           comment */\n",                            // 17
        "        let text = \"\"\"\n",                        // 18
        "        // string body\n",                           // 19
        "        \"\"\"\n",                                   // 20
        "        _ = text\n",                                 // 21
        "        return value + seed // trailing\n",          // 22
        "    }\n",                                            // 23
        "    public subscript(index: Int) -> Int {\n",        // 24
        "        index + 1\n",                                // 25
        "    }\n",                                            // 26
        "}\n",                                                // 27
    );
    assert_eq!(
        spans(source),
        Some(vec![
            (2, 2),
            (3, 5),
            (6, 8),
            (9, 9),
            (11, 23),
            (24, 26),
        ])
    );
    assert_eq!(
        swift::first_executable_line(source, &BTreeSet::from([10, 12, 13, 16, 17])),
        Some(None)
    );
    assert_eq!(
        swift::first_executable_line(source, &BTreeSet::from([12, 19, 22])),
        Some(Some(19))
    );
    assert_eq!(spans("public func broken("), None);

    let root = crate::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/rules/coverage-patch/fixture/native-declaration-only-patch"),
    );
    let files = crate::codebase::ts_source::discover_files(&root, &[]);
    let sources = SourceStore::new(Arc::new(FileInventory::from_paths(&files)));
    assert_eq!(
        first_executable_changed_line(
            &root,
            "src/Contract.swift",
            &BTreeSet::from([1, 5]),
            1,
            &sources,
        ),
        None
    );
    assert_eq!(
        first_executable_changed_line(
            &root,
            "src/Uncovered.swift",
            &BTreeSet::from([3]),
            1,
            &sources,
        ),
        Some(3)
    );
}

#[test]
fn swift_enum_associated_value_defaults_are_executable() {
    let source = concat!(
        "public enum Event {\n",                      // 1
        "    case plain\n",                           // 2
        "    case named(id: String)\n",               // 3
        "    case withDefault(\n",                    // 4
        "        id: Int = makeId()\n",               // 5
        "    )\n",                                    // 6
        "    case saved(\n",                          // 7
        "        id: Int = // assigned upstream\n",   // 8
        "            makeId()\n",                     // 9
        "    )\n",                                    // 10
        "}\n",                                        // 11
    );
    assert_eq!(spans(source), Some(vec![(5, 5), (9, 9)]));
    assert_eq!(
        swift::first_executable_line(source, &BTreeSet::from([2, 3, 4, 7, 8])),
        Some(None)
    );
    assert_eq!(
        swift::first_executable_line(source, &BTreeSet::from([5])),
        Some(Some(5))
    );
    assert_eq!(
        swift::first_executable_line(source, &BTreeSet::from([9])),
        Some(Some(9))
    );

    let wrapper = concat!(
        "@inline(__always)\n",                                  // 1 (metadata on func)
        "public func compute(\n",                               // 2
        "    @Clamped(max: loadLimit())\n",                     // 3 (param wrapper call)
        "    input: Int) -> Int {\n",                           // 4
        "    @available(iOS 17, *)\n",                          // 5 (metadata on property)
        "    @Clamped(max: loadLimit())\n",                     // 6 (local wrapper call)
        "    var count = 0\n",                                  // 7
        "    return count + input\n",                           // 8
        "}\n",                                                  // 9
        "public struct Config {\n",                             // 10
        "    @Published public var name: String\n",             // 11 (bare attr stored prop)
        "    @Clamped(max: loadLimit())\n",                     // 12 (stored prop wrapper)
        "    public var limit: Int\n",                          // 13
        "}\n",                                                  // 14
    );
    assert_eq!(
        swift::first_executable_line(wrapper, &BTreeSet::from([1, 5, 11, 13])),
        Some(None)
    );
    assert_eq!(
        swift::first_executable_line(wrapper, &BTreeSet::from([3])),
        Some(Some(3))
    );
    assert_eq!(
        swift::first_executable_line(wrapper, &BTreeSet::from([6])),
        Some(Some(6))
    );
    assert_eq!(
        swift::first_executable_line(wrapper, &BTreeSet::from([12])),
        Some(Some(12))
    );
}
