use super::bindings::{self, variable_key, Variables};
use super::format::{computes, static_format};
use super::literal::string_expression;
use super::routine::{bodies, RoutineBody};
use super::unread::Executes;
use super::{
    body_origin, execution, significant, source_lines, statements, tokenize, word, DynamicSql,
    Origin, Token, TokenWithSpan,
};
use std::collections::BTreeSet;

/// Only literal and `EXECUTE format(...)` expressions become SQL facts. Runtime `||` concatenation outside `format` arguments is
/// intentionally opaque; assigned variables are invalidated on nonstatic write.
/// Also returns the `DO` statements that run an `EXECUTE` with a text that may be another one.
pub(in crate::migration) fn extract(sql: &str) -> (Vec<DynamicSql>, BTreeSet<usize>) {
    let mut result = Vec::new();
    let mut unread = BTreeSet::new();
    for body in bodies(sql) {
        let mut texts = Executes::default();
        result.extend(extract_body(&body, &mut texts));
        if body.executed && texts.any_unread() {
            unread.extend(body.source_order.first());
        }
    }
    (result, unread)
}

fn extract_body(body: &RoutineBody, texts: &mut Executes) -> Vec<DynamicSql> {
    let all = tokenize(&body.sql);
    let handler_free = !execution::has_exception_handler(&all);
    let mut variables = Variables::new();
    let mut blocks = bindings::Blocks::default();
    let mut result = Vec::new();
    let mut scope = execution::Scope::default();
    for (ordinal, statement) in statements(&all).into_iter().enumerate() {
        let code = significant(statement);
        let definite = scope.advance(&code);
        let executed = definite && body.executed;
        if code.is_empty() {
            continue;
        }
        blocks.enter(&code, &mut variables);
        let action = texts.action(&code);
        if let Some(at) = code.iter().position(|token| word(token, "EXECUTE")) {
            let origin = body_origin(body, code[at]);
            let read = executed_expression(&code[at + 1..], statement, &variables, body, origin);
            // `GRANT EXECUTE` and `EXECUTE FUNCTION` run no text.
            if action.first().is_some_and(|token| word(token, "EXECUTE")) {
                let variable = match execution_tokens(&action[1..]) {
                    [name] => variable_key(name),
                    _ => None,
                };
                texts.execute(variable, read.is_some());
            }
            if let Some(mut sql) = read {
                sql.executed &= executed;
                sql.handler_free = handler_free;
                sql.stored_routine = !body.executed;
                sql.trigger_function = body.trigger_function;
                sql.source_order = body
                    .source_order
                    .iter()
                    .copied()
                    .chain(std::iter::once(ordinal))
                    .collect();
                result.push(sql);
            }
            continue;
        }
        if let Some(at) = assignment_at(&code) {
            if let Some((qualifier, name)) = assignment_name(&code, at) {
                let origin = body_origin(body, code[at]);
                let mut value =
                    executed_expression(&code[at + 1..], statement, &variables, body, origin);
                if let Some(value) = &mut value {
                    // Retain syntactic SQL for policy facts, but invalidate definite
                    // execution when a conditional assignment can replace its value.
                    value.executed &= definite;
                }
                texts.write(Some(name.clone()), value.is_some());
                blocks.assign(qualifier.as_deref(), name, value, &mut variables);
            }
        }
    }
    if body.executed {
        execution::mark_rollbackable(&mut result, scope);
    }
    result
}

fn executed_expression(
    tokens: &[&TokenWithSpan],
    original: &[TokenWithSpan],
    variables: &Variables,
    body: &RoutineBody,
    origin: Origin,
) -> Option<DynamicSql> {
    let expression = execution_tokens(tokens);
    if expression.len() == 1 {
        if let Some(value) = variable_key(expression[0])
            .and_then(|name| variables.get(&name))
            .and_then(|value| value.as_ref())
        {
            let mut cloned = value.clone();
            cloned.execution_origin = Some(origin);
            return Some(cloned);
        }
    }
    static_expression(expression, original, body, origin)
}

fn execution_tokens<'a>(tokens: &'a [&TokenWithSpan]) -> &'a [&'a TokenWithSpan] {
    let end = tokens
        .iter()
        .position(|token| word(token, "INTO") || word(token, "USING"))
        .unwrap_or(tokens.len());
    &tokens[..end]
}

fn static_expression(
    tokens: &[&TokenWithSpan],
    original: &[TokenWithSpan],
    body: &RoutineBody,
    origin: Origin,
) -> Option<DynamicSql> {
    if let Some(value) = static_format(tokens, original, origin) {
        return Some(value);
    }
    if computes(tokens) {
        return None;
    }
    if let Some(decoded) = string_expression(tokens, Some(&body.sql), original) {
        let mut value = DynamicSql::anchored(decoded.sql, origin.line);
        value.anchor_offset = origin.offset;
        value.source_bytes = decoded
            .source_bytes
            .iter()
            .map(|part| {
                body.source_bytes
                    .get(part.offset)
                    .copied()
                    .unwrap_or(origin)
            })
            .collect();
        value.source_lines = source_lines(&value.sql, &value.source_bytes, origin.line);
        return Some(value);
    }
    None
}

fn assignment_name(
    tokens: &[&TokenWithSpan],
    assignment: usize,
) -> Option<(Option<String>, String)> {
    let prefix = &tokens[..assignment];
    let boundary = prefix.iter().rposition(|token| {
        matches!(&token.token, Token::Word(word) if word.quote_style.is_none()
            && matches!(word.value.to_ascii_uppercase().as_str(), "DECLARE" | "BEGIN" | "THEN" | "ELSE" | "LOOP"))
    });
    let target = &prefix[boundary.map_or(0, |index| index + 1)..];
    let name = target.first()?;
    if matches!(&name.token, Token::Word(word) if word.quote_style.is_none() && is_control_word(&word.value))
    {
        return None;
    }
    if let [qualifier, dot, name] = target {
        if matches!(dot.token, Token::Period) {
            return Some((Some(variable_key(qualifier)?), variable_key(name)?));
        }
    }
    Some((None, variable_key(name)?))
}

fn assignment_at(tokens: &[&TokenWithSpan]) -> Option<usize> {
    tokens
        .iter()
        .position(|token| matches!(token.token, Token::Assignment))
        .or_else(|| {
            tokens.iter().enumerate().find_map(|(index, token)| {
                if !matches!(token.token, Token::Eq) {
                    return None;
                }
                assignment_name(tokens, index).map(|_| index)
            })
        })
}

fn is_control_word(word: &str) -> bool {
    matches!(
        word.to_ascii_uppercase().as_str(),
        "IF" | "ELSIF" | "ELSEIF" | "WHILE" | "WHEN" | "EXIT" | "RETURN" | "BEGIN" | "LOOP"
    )
}

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod tests;
