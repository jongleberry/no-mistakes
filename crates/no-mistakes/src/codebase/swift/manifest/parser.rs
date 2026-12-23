use super::super::scanner::{
    find_label_colon, find_matching_delimiter, read_quoted_string, string_arg, Scanner,
};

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

/// Text from the first item to the last of a list, or of lists joined by `+`,
/// and the text after it.
pub(super) fn list_body<'a>(call_body: &'a str, label: &str) -> Option<(&'a str, &'a str)> {
    let label = find_label_colon(call_body, label)?;
    let next_code = |from: usize| {
        let mut scanner = Scanner::new(call_body);
        scanner.skip_to(from);
        std::iter::from_fn(move || scanner.next_code_index())
            .find(|index| !call_body.as_bytes()[*index].is_ascii_whitespace())
    };
    let list_end = |open: Option<usize>| {
        let open = open.filter(|open| call_body[*open..].starts_with('['))?;
        find_matching_delimiter(call_body, open, '[', ']')
    };
    let first = next_code(label + 1);
    let mut end = list_end(first)?;
    while let Some(plus) = next_code(end + 1).filter(|at| call_body[*at..].starts_with('+')) {
        let Some(next) = list_end(next_code(plus + 1)) else {
            break;
        };
        end = next;
    }
    Some((&call_body[first? + 1..end], &call_body[end + 1..]))
}

#[derive(Default)]
pub(super) struct Dependencies {
    pub names: Vec<String>,
    pub local: std::collections::BTreeSet<String>,
    pub products: std::collections::BTreeMap<String, String>,
}

pub(super) fn manifest_dependencies(dependencies_body: &str) -> Dependencies {
    let mut deps = Dependencies::default();
    let mut scanner = Scanner::new(dependencies_body);
    while let Some(index) = scanner.next_code_index() {
        let rest = &dependencies_body[index..];
        if rest.starts_with('"') {
            if let Some((value, next)) = read_quoted_string(dependencies_body, index) {
                deps.local.insert(value.clone());
                deps.names.push(value);
                scanner.skip_to(next);
            }
            continue;
        }
        let open = [".target", ".product", ".byName"]
            .into_iter()
            .find_map(|name| {
                rest.starts_with(&format!("{name}("))
                    .then_some(index + name.len())
            });
        if let Some(open) = open {
            if let Some(close) = find_matching_delimiter(dependencies_body, open, '(', ')') {
                if let Some(name) = string_arg(&dependencies_body[open + 1..close], "name") {
                    if rest.starts_with(".product(") {
                        if let Some(package) =
                            string_arg(&dependencies_body[open + 1..close], "package")
                        {
                            deps.products
                                .insert(name.clone(), package.to_ascii_lowercase());
                        }
                    } else {
                        deps.local.insert(name.clone());
                    }
                    deps.names.push(name);
                }
                scanner.skip_to(close + 1);
            }
        }
    }
    deps
}
