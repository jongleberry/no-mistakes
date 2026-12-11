use super::{atomic, word, TokenWithSpan};

pub(in crate::migration) fn statement_start(
    code: &[&TokenWithSpan],
    procedural: bool,
) -> Option<usize> {
    scan(code, procedural, &mut false)
}

pub(super) fn scan(
    code: &[&TokenWithSpan],
    procedural: bool,
    declarations: &mut bool,
) -> Option<usize> {
    let first = *code.first()?;
    if *declarations {
        if !word(first, "BEGIN") && !word(first, "DECLARE") {
            return None;
        }
        *declarations = false;
    }
    if !procedural
        && !["BEGIN", "IF", "ELSIF", "ELSE"]
            .iter()
            .any(|name| word(first, name))
    {
        return Some(0);
    }
    let mut at = 0;
    while at < code.len() {
        if procedural
            && crate::source::plpgsql_opening_label(code[at..].iter().map(|token| &token.token))
                .is_some()
        {
            at += 3;
            continue;
        }
        if procedural && word(code[at], "DECLARE") {
            at += code[at..]
                .iter()
                .take_while(|token| word(token, "DECLARE"))
                .count();
            if code.get(at).is_some_and(|token| word(token, "BEGIN")) {
                continue;
            }
            *declarations = true;
            return None;
        }
        if procedural && (word(code[at], "FOR") || word(code[at], "FOREACH")) {
            at += atomic::top_level_loop(&code[at..])? + 1;
            continue;
        }
        if [
            "CREATE", "ALTER", "DROP", "SET", "SELECT", "PERFORM", "RETURN", "UPDATE", "INSERT",
            "DELETE", "MERGE", "WITH",
        ]
        .iter()
        .any(|name| word(code[at], name))
        {
            // Once a SQL header starts, THEN/ELSE belong to its expressions.
            return Some(at);
        }
        if procedural && (word(code[at], "CASE") || word(code[at], "WHEN")) {
            if let Some(action) = atomic::case_action(&code[at..]) {
                at += action;
                continue;
            }
        }
        if ["IF", "ELSIF", "ELSEIF"]
            .iter()
            .any(|name| word(code[at], name))
        {
            if let Some(action) = atomic::conditional_action(&code[at..], "THEN") {
                at += action;
                continue;
            }
            at += code[at..].iter().position(|token| word(token, "THEN"))?;
        }
        if procedural && word(code[at], "WHILE") {
            if let Some(action) = atomic::conditional_action(&code[at..], "LOOP") {
                at += action;
                continue;
            }
        }
        at += 1;
    }
    None
}
