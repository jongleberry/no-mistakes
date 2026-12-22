use super::{
    arg, batch, children,
    response::{guard, mentions},
    selector, stable,
    syntax::{call, statements},
    text, DynamoOperationFact, Node,
};
use crate::native_retry::{field, Delay, Path};

pub(super) fn apply(
    op: &mut DynamoOperationFact,
    c: Node<'_>,
    body: Node<'_>,
    function: Node<'_>,
    s: &str,
    packages: &[(&str, &str)],
) {
    let Some(key) = field(op.operation) else {
        return;
    };
    let fallback = || super::response::classify(c, s, key);
    let Some(loop_node) = std::iter::successors(c.parent(), Node::parent)
        .take_while(|n| *n != function && n.kind() != "func_literal")
        .find(|n| n.kind() == "for_statement")
        .filter(|n| !children(*n).any(|c| c.kind() == "range_clause"))
    else {
        fallback().apply(op);
        return;
    };
    let package = |path: &str| {
        packages
            .iter()
            .find(|(id, p)| *p == path && stable(function, s, id, None))
            .map(|p| p.0)
    };
    let time = package("time").map(|pkg| (pkg, package("math/rand")));
    let path =
        batch::get(body, "RequestItems", s).and_then(|req| prove(c, req, loop_node, key, s, time));
    path.unwrap_or_else(fallback).apply(op);
}

pub(super) fn compact(n: Node<'_>, s: &str) -> String {
    text(n, s).split_whitespace().collect()
}

fn sleep(
    stmt: Node<'_>,
    s: &str,
    time: Option<(&str, Option<&str>)>,
    n: Node<'_>,
) -> Option<Delay> {
    let (pkg, rand) = time?;
    let c = call(stmt).filter(|c| selector(*c, s) == Some((pkg, "Sleep")))?;
    let v = arg(c, 0)?;
    if !super::delay::positive(v, s, pkg, rand, super::bounds::counter(n, s)) {
        return Some(Delay::Unknown);
    }
    let literal = match v.kind() {
        "selector_expression" => true,
        "binary_expression" => {
            v.child_by_field_name("left")?.kind() == "int_literal"
                && text(v.child_by_field_name("operator")?, s) == "*"
                && v.child_by_field_name("right")?.kind() == "selector_expression"
        }
        _ => false,
    };
    Some(if literal {
        Delay::Literal
    } else {
        Delay::Computed
    })
}

fn prove(
    c: Node<'_>,
    req: Node<'_>,
    n: Node<'_>,
    key: &str,
    s: &str,
    time: Option<(&str, Option<&str>)>,
) -> Option<Path> {
    let stmts = statements(n).collect::<Vec<_>>();
    let (first, mut tail) = stmts.split_first()?;
    if c.parent()?.parent()? != *first
        || !matches!(
            first.kind(),
            "short_var_declaration" | "assignment_statement"
        )
    {
        return None;
    }
    let lhs = first.child_by_field_name("left")?;
    let response = text(lhs.named_child(0)?, s);
    let err = text(lhs.named_child(1)?, s);
    let pending = text(req, s);
    if req.kind() != "identifier" || response == pending || err == pending {
        return None;
    }
    let bounded = super::bounds::bounded(n, s);
    if let [v, rest @ ..] = tail {
        if guard(*v, s, &format!("{err}!=nil")) {
            tail = rest;
        }
    }
    if tail.is_empty() || matches!(tail,[v] if sleep(*v,s,time,n).is_some_and(|d|d!=Delay::Unknown))
    {
        let header = children(n).find(|c| c.kind() == "for_clause")?;
        return (bounded && !mentions(header, s, pending)).then_some(Path::Full);
    }
    let (update, rest) = tail.split_first()?;
    if response == "_"
        || update.kind() != "assignment_statement"
        || compact(*update, s) != format!("{pending}={response}.{key}")
    {
        return None;
    }
    tail = match rest {
        [v, more @ ..] if guard(*v, s, &format!("len({pending})==0")) => more,
        _ => rest,
    };
    let delay = match tail {
        [] => Delay::Immediate,
        [stmt] if stmt.kind() == "expression_statement" => sleep(*stmt, s, time, n)?,
        _ => return None,
    };
    let forward = (first.kind() == "assignment_statement").then_some((response, key));
    let path = super::exhaustion::exhaustion(n, s, pending, forward);
    Some(crate::native_retry::subset(bounded, delay, path))
}
