use syn::Attribute;

pub(super) fn is_always_false_cfg(attr: &Attribute) -> bool {
    let Ok(list) = attr.meta.require_list() else {
        return false;
    };
    let s = list.tokens.to_string();
    matches!(
        s.replace(char::is_whitespace, "").as_str(),
        "any()" | "false"
    )
}

pub(super) fn cfg_attr_has_ignore(attr: &Attribute) -> bool {
    let Ok(list) = attr.meta.require_list() else {
        return false;
    };
    list.tokens.to_string().split(',').skip(1).any(|part| {
        let trimmed = part.trim();
        trimmed == "ignore" || trimmed.starts_with("ignore ") || trimmed.starts_with("ignore=")
    })
}

pub(super) fn attr_segments(attr: &Attribute) -> Vec<String> {
    attr.path()
        .segments
        .iter()
        .map(|s| s.ident.to_string())
        .collect()
}
