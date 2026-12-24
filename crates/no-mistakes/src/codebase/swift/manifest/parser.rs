use super::super::scanner::{find_label_colon, find_matching_delimiter, Scanner};

pub(super) struct TargetKind {
    pub(super) name: &'static str,
    is_test: bool,
    default_source_root: Option<&'static str>,
    /// `.plugin(...)` without this label is a product or a use of a plugin.
    required_label: Option<&'static str>,
}

const fn kind(name: &'static str, default_source_root: Option<&'static str>) -> TargetKind {
    TargetKind {
        name,
        is_test: false,
        default_source_root,
        required_label: None,
    }
}

pub(super) const TARGET_KINDS: [TargetKind; 7] = [
    TargetKind {
        is_test: true,
        ..kind("testTarget", Some("Tests"))
    },
    kind("executableTarget", Some("Sources")),
    kind("macro", Some("Sources")),
    kind("systemLibrary", Some("Sources")),
    kind("binaryTarget", None),
    TargetKind {
        required_label: Some("capability"),
        ..kind("plugin", Some("Plugins"))
    },
    kind("target", Some("Sources")),
];

pub(super) struct TargetCall<'a> {
    pub(super) start: usize,
    pub(super) is_test: bool,
    pub(super) default_source_root: Option<&'static str>,
    pub(super) body: &'a str,
}

pub(super) fn target_calls(source: &str) -> Vec<TargetCall<'_>> {
    let mut calls = Vec::new();
    let mut scanner = Scanner::new(source);
    while let Some(start) = scanner.next_code_index() {
        let Some(name) = source[start..].strip_prefix('.') else {
            continue;
        };
        let is_called = |kind: &&TargetKind| {
            let rest = name.strip_prefix(kind.name);
            rest.is_some_and(|rest| rest.starts_with('('))
        };
        let Some(kind) = TARGET_KINDS.iter().find(is_called) else {
            continue;
        };
        let open = start + 1 + kind.name.len();
        let Some(close) = find_matching_delimiter(source, open, '(', ')') else {
            continue;
        };
        scanner.skip_to(close + 1);
        let body = &source[open + 1..close];
        let required = kind.required_label;
        if required.is_none_or(|label| find_label_colon(body, label).is_some()) {
            calls.push(TargetCall {
                start,
                is_test: kind.is_test,
                default_source_root: kind.default_source_root,
                body,
            });
        }
    }
    calls
}
