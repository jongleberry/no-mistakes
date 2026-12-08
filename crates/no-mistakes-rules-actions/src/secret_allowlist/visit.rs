use crate::secret_references::{collect as collect_refs, SecretReference as SecretRef};
use crate::yaml_document::Document;
use granit_parser::ScalarStyle;
use serde_yaml::Value;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum IfScope {
    Action,
    Runs,
    Job,
    Step,
    Steps,
    Plain,
}

pub(super) struct FoundRef {
    pub(super) name: Option<String>,
    pub(super) line: usize,
}

#[derive(Default)]
pub(super) struct WalkOutput {
    pub(super) refs: Vec<FoundRef>,
    pub(super) merge_lines: Vec<usize>,
    pub(super) step_uses: Vec<(String, usize)>,
}

fn child_scope(scope: IfScope, key: Option<&str>) -> IfScope {
    match (scope, key) {
        (IfScope::Action, Some("runs")) => IfScope::Runs,
        (IfScope::Runs | IfScope::Job, Some("steps")) => IfScope::Steps,
        _ => IfScope::Plain,
    }
}

pub(super) fn visit(
    value: &Value,
    node: Option<usize>,
    document: &Document,
    bare: bool,
    scope: IfScope,
    out: &mut WalkOutput,
) {
    match value {
        Value::String(text) => {
            let line = node.and_then(|id| document.node_line(id)).unwrap_or(1);
            let mut refs = collect_refs(text, bare);
            if let Some(id) = node {
                resolve_scalar_lines(document.resolved(id), bare, &mut refs);
                for item in refs {
                    out.refs.push(FoundRef {
                        name: item.name,
                        line: item.line_offset,
                    });
                }
            } else {
                for _ in refs {
                    out.refs.push(FoundRef { name: None, line });
                }
            }
        }
        Value::Mapping(mapping) => {
            if scope == IfScope::Step {
                if let Some(uses) = mapping
                    .get(Value::String("uses".to_owned()))
                    .and_then(Value::as_str)
                {
                    let uses_line = node
                        .and_then(|id| document.field_line(id, "uses"))
                        .or_else(|| node.and_then(|id| document.node_line(id)))
                        .unwrap_or(1);
                    out.step_uses.push((uses.to_owned(), uses_line));
                }
            }
            for (key, child_value) in mapping {
                let name = key.as_str();
                if name == Some("<<") {
                    let merge_line = node
                        .and_then(|id| document.field_line(id, "<<"))
                        .or_else(|| node.and_then(|id| document.node_line(id)))
                        .unwrap_or(1);
                    out.merge_lines.push(merge_line);
                    continue;
                }
                let child = name.and_then(|key| node.and_then(|id| document.field(id, key)));
                let bare = matches!(scope, IfScope::Job | IfScope::Step) && name == Some("if");
                visit(
                    child_value,
                    child,
                    document,
                    bare,
                    child_scope(scope, name),
                    out,
                );
            }
        }
        Value::Sequence(values) => {
            let nodes = node.and_then(|id| document.sequence(id));
            let item_scope = if scope == IfScope::Steps {
                IfScope::Step
            } else {
                IfScope::Plain
            };
            for (index, item) in values.iter().enumerate() {
                visit(
                    item,
                    nodes.and_then(|items| items.get(index)).copied(),
                    document,
                    false,
                    item_scope,
                    out,
                );
            }
        }
        Value::Tagged(tagged) => visit(&tagged.value, node, document, bare, scope, out),
        _ => {}
    }
}

fn resolve_scalar_lines(resolved: &crate::yaml_document::Node, bare: bool, refs: &mut [SecretRef]) {
    if resolved.end_line <= resolved.line {
        for item in refs {
            item.line_offset = resolved.line;
        }
        return;
    }
    let mut authored = resolved.raw.as_deref().map(|raw| {
        let source = if resolved.scalar_style == Some(ScalarStyle::SingleQuoted) {
            std::borrow::Cow::Owned(raw.replace("''", "'"))
        } else {
            std::borrow::Cow::Borrowed(raw)
        };
        collect_refs(&source, bare)
    });
    for item in refs {
        let matched = authored.as_mut().and_then(|list| {
            let pos = list.iter().position(|raw| same_secret(raw, item))?;
            Some(list.remove(pos))
        });
        let offset = matched.map_or(item.line_offset, |raw| raw.line_offset);
        item.line_offset = clamp_line(resolved, offset);
    }
}

fn same_secret(left: &SecretRef, right: &SecretRef) -> bool {
    match (&left.name, &right.name) {
        (Some(left), Some(right)) => left.eq_ignore_ascii_case(right),
        (None, None) => true,
        _ => false,
    }
}

fn clamp_line(resolved: &crate::yaml_document::Node, line_offset: usize) -> usize {
    let line = resolved.line + line_offset;
    if resolved.end_line >= resolved.line && line > resolved.end_line {
        resolved.end_line
    } else {
        line
    }
}
