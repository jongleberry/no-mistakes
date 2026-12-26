use super::parse_helpers::clean_ident;
use tree_sitter::Node;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Parameter {
    label: String,
    defaulted: bool,
    pub(super) closure: bool,
    pub(super) uncertain: bool,
    variadic: bool,
    pub(super) alias: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Argument {
    label: Option<String>,
    trailing: bool,
}

fn label(node: Node<'_>, source: &str) -> String {
    node.child_by_field_name("external_name")
        .or_else(|| node.child_by_field_name("name"))
        .map_or_else(|| "_".into(), |n| clean_ident(&source[n.byte_range()]))
}

pub(super) fn parameters(node: Node<'_>, source: &str) -> Vec<Parameter> {
    let mut cursor = node.walk();
    node.named_children(&mut cursor)
        .filter(|n| n.kind() == "parameter")
        .map(|p| Parameter {
            label: label(p, source),
            uncertain: false,
            alias: p
                .child_by_field_name("type")
                .map(closure_base)
                .filter(|n| n.kind() == "user_type")
                .and_then(|n| super::parse_helpers::extract_type_name(n, source)),
            defaulted: p.next_sibling().is_some_and(|s| s.kind() == "="),
            closure: p.child_by_field_name("type").is_some_and(accepts_closure),
            variadic: p
                .child(p.child_count().saturating_sub(1))
                .is_some_and(|n| n.kind() == "..."),
        })
        .collect()
}

pub(super) fn accepts_closure(ty: Node<'_>) -> bool {
    closure_base(ty).kind() == "function_type"
}

// Optional and parenthesized aliases accept the same trailing closures as their expansion.
fn closure_base(mut ty: Node<'_>) -> Node<'_> {
    while matches!(
        ty.kind(),
        "optional_type" | "tuple_type" | "tuple_type_item"
    ) && ty.named_child_count() == 1
    {
        let Some(inner) = ty.named_child(0) else {
            break;
        };
        ty = inner;
    }
    ty
}

pub(super) fn arguments(node: Node<'_>, source: &str) -> Vec<Argument> {
    let mut args: Vec<_> = crate::codebase::swift::labeled_args(node, source)
        .into_iter()
        .map(|(label, _)| Argument {
            label: Some(clean_ident(label.as_deref().unwrap_or("_"))),
            trailing: false,
        })
        .collect();
    let mut cursor = node.walk();
    for suffix in node
        .named_children(&mut cursor)
        .filter(|n| n.kind() == "call_suffix")
    {
        let mut children = suffix.walk();
        let mut trailing_label = None;
        for child in suffix.named_children(&mut children) {
            match child.kind() {
                "simple_identifier" => {
                    trailing_label = Some(clean_ident(&source[child.byte_range()]));
                }
                "lambda_literal" | "annotated_lambda" => args.push(Argument {
                    label: trailing_label.take(),
                    trailing: true,
                }),
                _ => {}
            }
        }
    }
    args
}

fn accepts(p: &Parameter, arg: &Argument, possible: bool) -> bool {
    (!arg.trailing || p.closure || (possible && p.uncertain))
        && arg.label.as_ref().is_none_or(|name| name == &p.label)
}

pub(super) fn matches(params: &[Parameter], args: &[Argument], possible: bool) -> bool {
    if params.iter().all(|p| !p.defaulted && !p.variadic) {
        return params.len() == args.len()
            && params
                .iter()
                .zip(args)
                .all(|(p, a)| accepts(p, a, possible));
    }
    // A defaulted closure may need to leave the unlabeled trailing
    // argument for a later required parameter. Track every viable prefix.
    let mut viable = vec![false; args.len() + 1];
    viable[0] = true;
    for p in params {
        let mut repeating = false;
        let mut previous = viable[0];
        viable[0] &= p.defaulted || p.variadic;
        for (arg, slot) in args.iter().zip(&mut viable[1..]) {
            let consume = previous && accepts(p, arg, possible);
            repeating = p.variadic && (consume || (repeating && arg.label.as_deref() == Some("_")));
            previous = *slot;
            *slot = consume || repeating || (previous && (p.defaulted || p.variadic));
        }
    }
    viable[args.len()]
}

pub(super) fn signature(scope: &str, params: &[Parameter]) -> String {
    let mut result = format!("{scope}(");
    for p in params {
        result.push_str(&p.label);
        result.push(':');
    }
    result.push(')');
    result
}

// Resolve after the walk so aliases declared below the function are in scope.
pub(super) fn bind_closure_aliases(facts: &mut super::types::SwiftFileInvocations) {
    if facts.typealiases.is_empty() {
        return;
    }
    let index = crate::codebase::lang_frontends::native_syntax_gaps::ScopedBindingIndex::build(
        &facts.typealiases,
        |t| Some((t.block_id, t.alias.as_str())),
    );
    for decl in &mut facts.decls {
        for param in &mut decl.params {
            let Some(mut name) = param.alias.as_deref() else {
                continue;
            };
            let mut block = decl.block_id;
            for _ in 0..facts.typealiases.len() {
                let Some(alias) = index.lookup(&facts.block_parents, block, name, |_| true) else {
                    break;
                };
                if alias.closure {
                    param.closure = true;
                    break;
                }
                name = &alias.target;
                block = alias.block_id;
            }
            // Continue module lookup at the end of the lexical alias chain.
            // A nested alias shadows a different file's top-level spelling.
            if !param.closure && param.alias.as_deref() != Some(name) {
                param.alias = Some(name.to_owned());
            }
        }
    }
}
