use oxc_ast::ast::{CallExpression, Expression};

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TrpcCallFact {
    pub path: String,
    pub receiver: Option<String>,
}

pub fn finish_trpc_calls(calls: &mut Vec<TrpcCallFact>) {
    calls.sort_by(|left, right| (&left.path, &left.receiver).cmp(&(&right.path, &right.receiver)));
    calls.dedup();
}

pub fn procedure_path_from_call(call: &CallExpression<'_>) -> Option<TrpcCallFact> {
    scoped_procedure_path_from_call(call, None)
}

pub fn scoped_procedure_path_from_call(
    call: &CallExpression<'_>,
    scope: Option<&oxc_semantic::Scoping>,
) -> Option<TrpcCallFact> {
    let Expression::StaticMemberExpression(terminal) = &call.callee else {
        return None;
    };
    if !matches!(
        terminal.property.name.as_str(),
        "query"
            | "mutate"
            | "mutation"
            | "subscribe"
            | "subscription"
            | "useQuery"
            | "useMutation"
            | "useSuspenseQuery"
            | "useInfiniteQuery"
    ) {
        return None;
    }
    let mut segments = Vec::new();
    let mut current = &terminal.object;
    let receiver = loop {
        match current {
            Expression::StaticMemberExpression(member) => {
                segments.push(member.property.name.to_string());
                current = &member.object;
            }
            Expression::Identifier(id) => break super::reference_key(scope, id),
            _ => return None,
        }
    };
    if segments.is_empty() {
        return None;
    }
    segments.reverse();
    let restricted = segments.len() == 1
        || !matches!(
            terminal.property.name.as_str(),
            "query" | "mutation" | "mutate"
        );
    Some(TrpcCallFact {
        path: segments.join("."),
        receiver: restricted.then_some(receiver),
    })
}
