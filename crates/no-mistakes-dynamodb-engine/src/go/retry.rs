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
    let ancestors =
        std::iter::successors(c.parent(), |n| n.parent()).take_while(|n| *n != function);
    let Some(loop_node) = ancestors.clone().find(|n| n.kind() == "for_statement") else {
        let returned = ancestors.take(2).any(|n| n.kind() == "return_statement");
        if returned || forwarded(c, s, key) == Some(true) {
            Path::Return
        } else {
            Path::Discard
        }
        .apply(op);
        return;
    };
    if children(loop_node).any(|child| child.kind() == "range_clause") {
        Path::Discard.apply(op);
        return;
    }
    let time = packages
        .iter()
        .find(|(id, path)| *path == "time" && stable(function, s, id, None))
        .map(|p| p.0);
    let path =
        batch::get(body, "RequestItems", s).and_then(|req| prove(c, req, loop_node, key, s, time));
    path.unwrap_or(Path::Uncertain).apply(op);
}

fn compact(n: Node<'_>, s: &str) -> String {
    text(n, s).split_whitespace().collect()
}

fn bounded(n: Node<'_>, s: &str) -> bool {
    let Some(clause) = n.named_child(0).filter(|n| n.kind() == "for_clause") else {
        return false;
    };
    let (Some(init), Some(test), Some(step)) = (
        clause.child_by_field_name("initializer"),
        clause.child_by_field_name("condition"),
        clause.child_by_field_name("update"),
    ) else {
        return false;
    };
    let Some(id) = init.child_by_field_name("left") else {
        return false;
    };
    let id = text(id, s);
    compact(init, s) == format!("{id}:=0")
        && compact(step, s) == format!("{id}++")
        && compact(test, s)
            .strip_prefix(&format!("{id}<"))
            .and_then(|v| v.parse::<u32>().ok())
            .is_some_and(|v| v > 1)
}

fn sleep(stmt: Node<'_>, s: &str, time: Option<&str>) -> bool {
    let Some(pkg) = time else { return false };
    let Some(c) = call(stmt).filter(|c| selector(*c, s) == Some((pkg, "Sleep"))) else {
        return false;
    };
    let Some(delay) = arg(c, 0) else { return false };
    let duration = compact(delay, s);
    ["Second", "Millisecond", "Microsecond", "Nanosecond"]
        .iter()
        .any(|unit| {
            let suffix = format!("{pkg}.{unit}");
            duration == suffix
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
    time: Option<&str>,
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
    if response == pending || err == pending {
        return None;
    }
    if let [guard, rest @ ..] = tail {
        if compact(*guard, s) == format!("if{err}!=nil{{return{err}}}") {
            tail = rest;
        }
    }
    let Some((update, rest)) = tail.split_first() else {
        return Some(Path::Full);
    };
    if sleep(*update, s, time) && rest.is_empty() {
        return Some(Path::Full);
    }
    if req.kind() != "identifier"
        || response == "_"
        || update.kind() != "assignment_statement"
        || compact(*update, s) != format!("{pending}={response}.{key}")
    {
        return None;
    }
    tail = rest;
    if let [guard, rest @ ..] = tail {
        if compact(*guard, s) == format!("iflen({pending})==0{{break}}") {
            tail = rest;
        }
    }
    let delay = match tail {
        [] => false,
        [stmt] if stmt.kind() == "expression_statement" && sleep(*stmt, s, time) => true,
        _ => return None,
    };
    Some(Path::Subset {
        bounded: bounded(n, s),
        delay,
    })
}

fn forwarded(c: Node<'_>, s: &str, key: &str) -> Option<bool> {
    let stmt = c.parent()?.parent()?;
    if call(stmt) != Some(c) {
        return None;
    }
    let lhs = stmt.child_by_field_name("left")?;
    let out = text(lhs.named_child(0)?, s);
    if out == "_" {
        return None;
    }
    let next = stmt.next_named_sibling()?;
    if next.kind() != "return_statement" {
        return None;
    }
    Some(
        children(next.named_child(0)?)
            .any(|v| text(v, s) == out || compact(v, s) == format!("{out}.{key}")),
    )
}
