use super::{CompiledOptions, RULE_ID};
use no_mistakes_core::codebase::dotnet::csharp_http::parse_csharp;
use no_mistakes_core::codebase::rules::lexical_mask::csharp_code_mask;
use no_mistakes_core::codebase::rules::masked_source::{scan_masked_file, MaskedFileContext};
use no_mistakes_core::codebase::rules::source_access;
use no_mistakes_core::codebase::ts_source::SourceStore;
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::collections::BTreeSet;
use std::path::Path;
use tree_sitter::Node;

pub(super) fn check_file(
    root: &Path,
    path: &Path,
    opts: &CompiledOptions,
    sources: &SourceStore,
    defer_suppression: bool,
) -> Vec<RuleFinding> {
    scan_masked_file(
        MaskedFileContext::new(root, path, RULE_ID, &opts.allow, sources, defer_suppression),
        csharp_code_mask,
        |code, masked, rel| {
            let Some(tree) = parse_csharp(code) else {
                return vec![source_access::unanalyzable_source(
                    root,
                    path,
                    RULE_ID,
                    "cannot parse C# delegates",
                )];
            };
            let mut lines = BTreeSet::new();
            let mut gaps = Vec::new();
            let mut stack = vec![(tree.root_node(), false)];
            while let Some((node, in_error)) = stack.pop() {
                if node.has_error() && configured(node, code, opts)
                    || in_error && lost_call(node, masked, opts)
                {
                    let mut gap = no_mistakes_rule_kernel::source_access::input_failure(
                        root,
                        path,
                        RULE_ID,
                        "syntax error in a configured C# call",
                        "fix the call syntax and rerun",
                    );
                    gap.line = node.start_position().row + 1;
                    gaps.push(gap);
                    continue;
                }
                let damaged = node.is_error() || in_error && node.has_error();
                stack.extend(node.named_children(&mut node.walk()).map(|child| {
                    (
                        child,
                        damaged || in_error && node.kind() == "member_access_expression",
                    )
                }));
                if node.kind() != "argument_list" || !has_async_delegate(node, code) {
                    continue;
                }
                let Some(call) = node.parent() else { continue };
                let line = call.start_position().row + 1;
                if call.kind() == "implicit_object_creation_expression"
                    && target_type(call, code).is_none()
                    && !opts.constructors.is_empty()
                {
                    let mut gap = no_mistakes_rule_kernel::source_access::input_failure(
                        root,
                        path,
                        RULE_ID,
                        "cannot determine the target type of new(...) with an async lambda",
                        "write the constructor type explicitly",
                    );
                    gap.line = line;
                    gaps.push(gap);
                } else if configured(call, code, opts) {
                    lines.insert(line);
                }
            }
            lines
                .into_iter()
                .map(|line| RuleFinding {
                    causes: Vec::new(),
                    uncovered_lines: Vec::new(),
                    rule: RULE_ID.to_string(),
                    file: rel.to_string(),
                    line,
                    message: opts.message.clone(),
                    import: None,
                    target: None,
                })
                .chain(gaps)
                .collect()
        },
    )
}

// Recovery can discard the invocation itself. Inspect identifiers in the damaged
// subtree, using the mask only to exclude examples in comments and literal text.
fn lost_call(node: Node<'_>, masked: &str, opts: &CompiledOptions) -> bool {
    node.kind() == "identifier"
        && opts
            .methods
            .iter()
            .chain(&opts.constructors)
            .any(|target| target.rsplit('.').next() == Some(&masked[node.byte_range()]))
        && masked[node.end_byte()..]
            .trim_start()
            .starts_with(['(', '<'])
}

fn has_async_delegate(args: Node<'_>, source: &str) -> bool {
    let mut cursor = args.walk();
    let found = args
        .named_children(&mut cursor)
        .filter(|arg| arg.kind() == "argument")
        .any(|arg| {
            let mut children = arg.walk();
            let direct = arg.named_children(&mut children).any(|child| {
                matches!(
                    child.kind(),
                    "lambda_expression" | "anonymous_method_expression"
                ) && child.named_children(&mut child.walk()).any(|modifier| {
                    modifier.kind() == "modifier" && &source[modifier.byte_range()] == "async"
                })
            });
            direct
        });
    found
}

fn configured(call: Node<'_>, source: &str, opts: &CompiledOptions) -> bool {
    let (name, targets) = match call.kind() {
        "invocation_expression" => (call.child_by_field_name("function"), &opts.methods),
        "object_creation_expression" => (call.child_by_field_name("type"), &opts.constructors),
        "implicit_object_creation_expression" => (target_type(call, source), &opts.constructors),
        _ => return false,
    };
    let Some(name) = name else { return false };
    let base = match name.kind() {
        "nullable_type" => name.child_by_field_name("type"),
        "conditional_access_expression" => name.named_child(1),
        _ => None,
    }
    .unwrap_or(name);
    let simple = base.child_by_field_name("name").unwrap_or(base);
    let id = if simple.kind() == "generic_name" {
        simple.named_child(0).unwrap_or(simple)
    } else {
        simple
    };
    let full = &source[name.start_byte()..id.end_byte()];
    targets.iter().any(|target| {
        &source[id.byte_range()] == target
            || full == target
            || full
                .strip_suffix(target)
                .is_some_and(|prefix| prefix.ends_with('.'))
    })
}

// Only use a type supplied directly by the enclosing declaration. A surrounding
// declaration is not evidence for the type of a nested argument or lambda body.
fn target_type<'a>(call: Node<'a>, source: &str) -> Option<Node<'a>> {
    let parent = call.parent()?;
    match parent.kind() {
        "variable_declarator" => parent.parent()?.child_by_field_name("type"),
        "property_declaration" => parent.child_by_field_name("type"),
        "arrow_expression_clause" => {
            let owner = parent.parent()?;
            // An async member declares a task-like wrapper, not the constructed type.
            if owner
                .named_children(&mut owner.walk())
                .any(|part| part.kind() == "modifier" && &source[part.byte_range()] == "async")
            {
                return None;
            }
            owner
                .child_by_field_name("returns")
                .or_else(|| owner.child_by_field_name("type"))
        }
        _ => None,
    }
}
