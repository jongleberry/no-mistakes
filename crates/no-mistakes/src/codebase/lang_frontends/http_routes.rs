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
    pub methods: Vec<String>,
    pub line: usize,
    pub gap_line: Option<usize>,
}

impl Mapping {
    pub fn emit(&self, prefix: &Self, handler: &str, file: &mut LangFileFacts) {
        let gap_line = prefix.gap_line.or(self.gap_line);
        let owner = file.path.clone();
        let mut methods = prefix.methods.clone();
        methods.extend(self.methods.iter().cloned());
        if methods.is_empty() || methods.iter().any(|m| m == "*") {
            methods.clear();
            methods.push("*".into());
        }
        for base in &prefix.paths {
            for suffix in &self.paths {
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
    }
}

#[path = "spring.rs"]
mod spring;
pub(super) use spring::spring;
