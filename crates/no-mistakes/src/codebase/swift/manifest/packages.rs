use super::super::scanner::{find_matching_delimiter, Scanner};
use super::arguments::{has_value, literal_argument};
use std::collections::BTreeMap;

/// A `.package(path:)` call, which names a package in another folder.
pub(super) struct LocalPackage {
    pub(super) start: usize,
    /// `None` when the path is not one whole literal.
    path: Option<String>,
    name: Option<String>,
    has_name: bool,
}

pub(super) fn local_packages(source: &str) -> Vec<LocalPackage> {
    let mut packages = Vec::new();
    let mut scanner = Scanner::new(source);
    while let Some(start) = scanner.next_code_index() {
        if !source[start..].starts_with(".package(") {
            continue;
        }
        let open = start + ".package".len();
        let Some(close) = find_matching_delimiter(source, open, '(', ')') else {
            continue;
        };
        scanner.skip_to(close + 1);
        let body = &source[open + 1..close];
        if has_value(body, "path") {
            packages.push(LocalPackage {
                start,
                path: literal_argument(body, "path"),
                name: literal_argument(body, "name"),
                has_name: has_value(body, "name"),
            });
        }
    }
    packages
}

impl LocalPackage {
    /// Why this package is not read, or not completely.
    pub(super) fn unread_message(&self) -> Option<&'static str> {
        if self.path.is_none() {
            return Some(
                "This local package is left out because its path is not a string literal or a \
                 top-level `let` string constant, so a change in it does not select the tests that \
                 use it. Write the path as a literal.",
            );
        }
        (self.has_name && self.name.is_none()).then_some(
            "This local package goes by the name of its folder because its name is not a string \
             literal or a top-level `let` string constant. Write the name as a literal.",
        )
    }
}

pub(crate) fn parse_local_package_paths(source: &str) -> Vec<String> {
    parse_local_package_bindings(source).into_keys().collect()
}

/// The identity of each local package by its path.
pub(crate) fn parse_local_package_bindings(source: &str) -> BTreeMap<String, String> {
    let packages = local_packages(source).into_iter();
    let bindings = packages.filter_map(|package| {
        let path = package.path?;
        let folder = path.trim_end_matches('/').rsplit('/').next();
        let identity = package.name.as_deref().or(folder).unwrap_or(&path);
        let identity = identity.to_ascii_lowercase();
        Some((path, identity))
    });
    bindings.collect()
}
