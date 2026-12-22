use super::{
    arg, batch, children, selector, stable,
    syntax::{call, statements},
    text, DynamoOperationFact, Node,
};
use crate::native_retry::{field, Path};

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
    else {
        fallback().apply(op);
        return;
    };
    if children(loop_node).any(|child| child.kind() == "range_clause") {
        fallback().apply(op);
        return;
    }
    let time = packages
        .iter()
        .find(|(id, path)| *path == "time" && stable(function, s, id, None))
        .map(|p| p.0);
    let rand = packages
        .iter()
        .find(|(id, path)| *path == "math/rand" && stable(function, s, id, None))
        .map(|p| p.0);
    let time = time.map(|pkg| (pkg, rand));
    let path =
        batch::get(body, "RequestItems", s).and_then(|req| prove(c, req, loop_node, key, s, time));
    path.unwrap_or_else(fallback).apply(op);
}

pub(super) fn compact(n: Node<'_>, s: &str) -> String {
    text(n, s).split_whitespace().collect()
}

fn sleep(stmt: Node<'_>, s: &str, time: Option<(&str, Option<&str>)>, n: Node<'_>) -> bool {
    let Some((pkg, rand)) = time else {
        return false;
    };
    let Some(c) = call(stmt).filter(|c| selector(*c, s) == Some((pkg, "Sleep"))) else {
        return false;
    };
    let Some(delay) = arg(c, 0) else { return false };
    let duration = compact(delay, s);
    let counter = super::bounds::counter(n, s);

    ["Second", "Millisecond", "Microsecond", "Nanosecond"]
        .iter()
        .any(|unit| {
            let suffix = format!("{pkg}.{unit}");
            counter.is_some_and(|(id, max)| {
                // Even the largest shift plus jitter must fit signed nanoseconds.
                max <= 34
                    && (duration == format!("{pkg}.Duration(1<<{id})*{suffix}")
                        || duration == format!("{suffix}<<{id}")
                        || rand.is_some_and(|r| {
                            duration
                                .strip_prefix(&format!("{pkg}.Duration(1<<{id}+{r}.Intn("))
                                .and_then(|s| s.strip_suffix(&format!("))*{suffix}")))
                                .and_then(|v| v.parse::<u16>().ok())
                                .is_some_and(|v| v > 0)
                        }))
            }) || duration == suffix
                || duration
                    .strip_suffix(&format!("*{suffix}"))
                    .and_then(|v| v.parse::<u32>().ok())
                    .is_some_and(|n| n > 0)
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
    if let [guard, rest @ ..] = tail {
        if super::response::guard(*guard, s, &format!("{err}!=nil")) {
            tail = rest;
        }
    }
    let full = || {
        // A for-clause may rebind or index the request between calls.
        let header = children(n).find(|c| c.kind() == "for_clause")?;
        let mut stack = vec![header];
        while let Some(part) = stack.pop() {
            if part.kind() == "identifier" && text(part, s) == pending {
                return None;
            }
            stack.extend(children(part));
        }
        super::bounds::bounded(n, s).then_some(Path::Full)
    };
    let Some((update, rest)) = tail.split_first() else {
        return full();
    };
    if sleep(*update, s, time, n) && rest.is_empty() {
        return full();
    }
    if response == "_"
        || update.kind() != "assignment_statement"
        || compact(*update, s) != format!("{pending}={response}.{key}")
    {
        return None;
    }
    tail = rest;
    if let [guard, rest @ ..] = tail {
        if super::response::guard(*guard, s, &format!("len({pending})==0")) {
            tail = rest;
        }
    }
    let delay = match tail {
        [] => false,
        [stmt] if stmt.kind() == "expression_statement" && sleep(*stmt, s, time, n) => true,
        _ => return None,
    };
    Some(crate::native_retry::subset(
        super::bounds::bounded(n, s),
        delay,
        || {
            super::exhaustion::exhaustion(
                n,
                s,
                pending,
                (first.kind() == "assignment_statement").then_some((response, key)),
            )
        },
    ))
}
