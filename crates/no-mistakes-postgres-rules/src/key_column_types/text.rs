use super::compile::Compiled;

pub(super) fn allowed_description(compiled: &Compiled) -> String {
    let mut types = compiled.allowed_types.clone();
    if compiled.allow_enum_types {
        types.push("an enum".into());
    }
    match types.as_slice() {
        [only] => only.clone(),
        [first, second] => format!("{first} or {second}"),
        _ => format!(
            "{}, or {}",
            types[..types.len() - 1].join(", "),
            types.last().unwrap()
        ),
    }
}

pub(super) fn display_type(data_type: &str) -> String {
    let Some((base, suffix)) = data_type.rsplit_once('(') else {
        return data_type.to_string();
    };
    let Some(modifier) = suffix.strip_suffix(')') else {
        return data_type.to_string();
    };
    if !base.eq_ignore_ascii_case("character varying")
        || !modifier
            .chars()
            .all(|character| character.is_ascii_digit() || matches!(character, ',' | ' '))
    {
        return data_type.to_string();
    }
    base.to_string()
}
