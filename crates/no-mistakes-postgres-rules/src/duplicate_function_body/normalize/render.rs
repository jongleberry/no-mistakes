use super::super::token_class;
use super::Settings;
use sqlparser::keywords::Keyword;
use sqlparser::tokenizer::{Token, Word};
use std::collections::BTreeMap;

#[derive(Default)]
pub(super) struct Names {
    next: u32,
    assigned: BTreeMap<String, String>,
}

pub(super) fn render(
    token: &Token,
    call: bool,
    name: bool,
    settings: &Settings,
    names: &mut Names,
) -> String {
    match token {
        Token::Number(_, _) => "0".to_string(),
        Token::Word(word) => render_word(word, call, name, settings, names),
        Token::DoubleQuotedString(value) => render_name(value, call, true, settings, names),
        other if token_class::is_string(other) => "'?'".to_string(),
        other => other.to_string(),
    }
}

fn render_word(
    word: &Word,
    call: bool,
    name: bool,
    settings: &Settings,
    names: &mut Names,
) -> String {
    let keyword = word.quote_style.is_none() && word.keyword != Keyword::NoKeyword;
    if keyword && !call && !name {
        return word.value.to_ascii_uppercase();
    }
    render_name(
        &word.value,
        call,
        word.quote_style.is_some(),
        settings,
        names,
    )
}

fn render_name(
    value: &str,
    call: bool,
    quoted: bool,
    settings: &Settings,
    names: &mut Names,
) -> String {
    if call {
        return if quoted {
            value.to_string()
        } else {
            value.to_ascii_lowercase()
        };
    }
    let upper = value.to_ascii_uppercase();
    if upper == "NEW" || upper == "OLD" || upper.starts_with("TG_") {
        return upper;
    }
    if settings.keep_identifiers.iter().any(|kept| kept == &upper) {
        return if quoted {
            format!("\"{value}\"")
        } else {
            upper
        };
    }
    if settings.normalize_identifiers {
        let key = if quoted {
            format!("\"{value}\"")
        } else {
            upper
        };
        return placeholder(names, key);
    }
    if quoted {
        format!("\"{value}\"")
    } else {
        value.to_ascii_lowercase()
    }
}

fn placeholder(names: &mut Names, key: String) -> String {
    if let Some(existing) = names.assigned.get(&key) {
        return existing.clone();
    }
    names.next += 1;
    let assigned = format!("ID{}", names.next);
    names.assigned.insert(key, assigned.clone());
    assigned
}
