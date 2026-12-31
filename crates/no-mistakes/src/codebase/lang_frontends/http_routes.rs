pub(super) fn join_route(prefix: Option<&str>, path: &str) -> String {
    let path = normalize_path(path);
    match prefix.map(str::trim).filter(|value| !value.is_empty()) {
        None => path,
        Some(prefix) => format!("{}{path}", normalize_path(prefix).trim_end_matches('/')),
    }
}

fn normalize_path(raw: &str) -> String {
    if raw.starts_with('/') {
        raw.to_string()
    } else {
        format!("/{raw}")
    }
}

use super::{
    facts::LangFileFacts,
    http_evidence::{route_pairs_from_facts, NativeRouteFact},
};
use tree_sitter::Node;

pub(super) fn children(n: Node<'_>) -> impl Iterator<Item = Node<'_>> {
    (0..n.named_child_count())
        .filter_map(move |i| n.named_child(i as _))
        .filter(|c| !c.is_extra())
}

#[derive(Default, Clone, Debug, PartialEq, Eq)]
pub(super) struct Mapping {
    pub paths: Vec<String>,
    pub localized: std::collections::BTreeMap<String, Vec<String>>,
    pub methods: Vec<String>,
    pub defaults: Vec<String>,
    pub line: usize,
    pub gap_line: Option<usize>,
    pub path_argument: bool,
}

impl Mapping {
    pub(super) fn merged_methods(&self, prefix: &Self) -> Vec<String> {
        let mut methods = prefix.methods.clone();
        methods.extend(self.methods.iter().cloned());
        if methods.is_empty() || methods.iter().any(|m| m == "*") {
            methods.clear();
            methods.push("*".into());
        }
        methods
    }

    pub fn emit(&self, prefix: &Self, handler: &str, file: &mut LangFileFacts) {
        let gap_line = prefix.gap_line.or(self.gap_line);
        let owner = file.path.clone();
        let methods = self.merged_methods(prefix);
        let mut emit = |bases: &[String], suffixes: &[String]| {
            for base in bases {
                for suffix in suffixes {
                    let path = if suffix.is_empty() && !base.is_empty() {
                        normalize_path(base)
                    } else {
                        join_route(Some(base), suffix)
                    };
                    for method in &methods {
                        let route = NativeRouteFact {
                            method: method.clone(),
                            path: path.clone(),
                            handler: handler.into(),
                            line: self.line,
                            implicit_head: method == "GET",
                        };
                        if let Some(line) = gap_line {
                            file.mount_handlers
                                .entry(line)
                                .or_default()
                                .insert((owner.clone(), route.clone()));
                        }
                        file.routes.push(route);
                    }
                }
            }
        };
        match (prefix.localized.is_empty(), self.localized.is_empty()) {
            (true, true) => emit(&prefix.paths, &self.paths),
            (true, false) => {
                for paths in self.localized.values() {
                    emit(&prefix.paths, paths);
                }
            }
            (false, true) => {
                for bases in prefix.localized.values() {
                    emit(bases, &self.paths);
                }
            }
            // Symfony AttributeClassLoader rejects the entire mapping on either mismatch.
            (false, false) if prefix.localized.keys().eq(self.localized.keys()) => {
                for (locale, bases) in &prefix.localized {
                    emit(bases, &self.localized[locale]);
                }
            }
            (false, false) => file.route_diagnostics.push((
                self.line,
                "Symfony route locales differ. Use the same locale keys on the class and method."
                    .into(),
            )),
        }
    }
}

pub(crate) fn append_unmatched_handler_note<'a>(
    message: &mut String,
    routes: impl Iterator<Item = &'a NativeRouteFact>,
) {
    let handlers = routes
        .filter(|route| route.path.is_empty())
        .map(|route| route.handler.as_str())
        .collect::<std::collections::BTreeSet<_>>();
    if handlers.is_empty() {
        return;
    }
    if !message.ends_with('.') {
        message.push('.');
    }
    for handler in handlers {
        message.push_str(&format!(
            " Handler `{handler}` has no readable route suffix; its clients cannot be matched."
        ));
    }
}

#[path = "spring.rs"]
mod spring;
pub(super) use spring::spring;
