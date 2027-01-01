use std::collections::BTreeMap;
use tree_sitter::{Node, Tree};

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum SwiftPathPart {
    Literal(String),
    Param(usize),
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub(crate) struct SwiftPathTemplate {
    pub(crate) parts: Vec<SwiftPathPart>,
}

impl SwiftPathTemplate {
    pub(crate) fn from_literal(value: String) -> Self {
        Self {
            parts: vec![SwiftPathPart::Literal(value)],
        }
    }

    pub(crate) fn as_literals(&self) -> Option<Vec<String>> {
        let mut out = Vec::new();
        for part in &self.parts {
            match part {
                SwiftPathPart::Literal(value) => out.push(value.clone()),
                SwiftPathPart::Param(_) => return None,
            }
        }
        (!out.is_empty()).then_some(out)
    }

    pub(crate) fn substitute(&self, args: &[Option<Vec<String>>]) -> Option<Vec<String>> {
        let mut joined = String::new();
        for part in &self.parts {
            match part {
                SwiftPathPart::Literal(value) => joined.push_str(value),
                SwiftPathPart::Param(idx) => joined.push_str(&args.get(*idx)?.as_ref()?.join("/")),
            }
        }
        let segs: Vec<String> = joined
            .split('/')
            .filter(|s| !s.is_empty())
            .map(str::to_string)
            .collect();
        (!segs.is_empty()).then_some(segs)
    }

    pub(crate) fn compose(&self, args: &[Option<SwiftPathTemplate>]) -> Option<SwiftPathTemplate> {
        let mut parts = Vec::new();
        for part in &self.parts {
            match part {
                SwiftPathPart::Literal(value) => parts.push(SwiftPathPart::Literal(value.clone())),
                SwiftPathPart::Param(idx) => {
                    parts.extend(args.get(*idx)?.as_ref()?.parts.iter().cloned());
                }
            }
        }
        (!parts.is_empty()).then_some(Self { parts })
    }
}

#[derive(Debug, Clone)]
pub(crate) struct SwiftPathHelper {
    pub(crate) name: String,
    pub(crate) is_reader: bool,
    pub(crate) template: Option<SwiftPathTemplate>,
    pub(crate) delegate: Option<(String, Vec<Option<SwiftPathTemplate>>)>,
}

#[derive(Debug, Clone)]
pub(crate) struct SwiftPathHelperCall {
    pub(crate) name: String,
    pub(crate) args: Vec<Option<Vec<String>>>,
    pub(crate) inside_sink: bool,
}

#[derive(Debug, Clone, Default)]
pub(crate) struct SwiftFileReadFacts {
    pub(crate) direct_paths: Vec<Vec<String>>,
    pub(crate) helpers: Vec<SwiftPathHelper>,
    pub(crate) helper_calls: Vec<SwiftPathHelperCall>,
}

pub(super) fn extract_swift_file_reads(tree: &Tree, source: &str) -> SwiftFileReadFacts {
    if !source.contains('"') {
        return SwiftFileReadFacts::default();
    }
    let mut funcs = Vec::new();
    collect_functions(tree.root_node(), &mut funcs);
    let mut helpers: Vec<_> = funcs
        .iter()
        .filter_map(|func| summarize_function(*func, source))
        .collect();
    resolve_local_helpers(&mut helpers);
    let mut facts = SwiftFileReadFacts {
        direct_paths: Vec::new(),
        helpers,
        helper_calls: Vec::new(),
    };
    for func in &funcs {
        collect_function_reads(*func, source, &mut facts);
    }
    facts.direct_paths.sort();
    facts.direct_paths.dedup();
    facts
}

fn collect_functions<'a>(node: Node<'a>, out: &mut Vec<Node<'a>>) {
    if node.kind() == "function_declaration" {
        out.push(node);
    }
    let mut cursor = node.walk();
    for child in node.named_children(&mut cursor) {
        collect_functions(child, out);
    }
}

fn summarize_function(func: Node<'_>, source: &str) -> Option<SwiftPathHelper> {
    let name = func
        .child_by_field_name("name")
        .map(|n| source[n.byte_range()].trim().to_string())?;
    let bindings = collect_bindings(func, source, func_params(func, source));
    let mut calls = Vec::new();
    collect_calls(func, &mut calls);
    let mut is_reader = false;
    let target_expr = if let Some(sink) = calls.iter().copied().find(|n| is_sink_call(*n, source)) {
        is_reader = true;
        sink_path_arg(sink, source)
    } else {
        return_expr(func)
    };
    let (mut template, mut delegate) = (None, None);
    if let Some(arg) = target_expr.filter(|e| !is_temp_expr(*e, source)) {
        template = eval_template(arg, source, &bindings);
        if template.is_none() {
            delegate = parse_delegate(arg, source, &bindings);
        }
    }
    if !is_reader && template.is_none() && delegate.is_none() {
        return None;
    }
    Some(SwiftPathHelper {
        name,
        is_reader,
        template,
        delegate,
    })
}

fn resolve_local_helpers(helpers: &mut [SwiftPathHelper]) {
    for _ in 0..6 {
        let mut changed = false;
        let snapshot = helpers.to_vec();
        for helper in helpers.iter_mut() {
            if helper.template.is_some() {
                continue;
            }
            let Some((ref target_name, ref args)) = helper.delegate else {
                continue;
            };
            if let Some(target) = snapshot
                .iter()
                .find(|h| h.name == *target_name && h.template.is_some())
            {
                if let Some(resolved) = target.template.as_ref().and_then(|t| t.compose(args)) {
                    helper.template = Some(resolved);
                    helper.is_reader |= target.is_reader;
                    changed = true;
                }
            }
        }
        if !changed {
            break;
        }
    }
}

fn collect_function_reads(func: Node<'_>, source: &str, facts: &mut SwiftFileReadFacts) {
    let bindings = collect_bindings(func, source, func_params(func, source));
    let mut calls = Vec::new();
    collect_calls(func, &mut calls);
    for call in calls {
        if is_sink_call(call, source) {
            record_sink_read(call, source, &bindings, facts);
        } else if let Some(hc) = build_helper_call(call, source, &bindings, false) {
            facts.helper_calls.push(hc);
        }
    }
}

include!("file_reads_ast.rs");
include!("file_reads_eval.rs");

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
#[path = "file_reads_tests.rs"]
mod tests;
