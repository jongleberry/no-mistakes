use super::split_separator;

pub(super) fn rust_callback(method: &str) -> Option<usize> {
    match method {
        "fold" | "try_fold" => Some(1),
        "for_each" | "try_for_each" | "map" | "filter" | "filter_map" | "flat_map" | "inspect"
        | "find" | "find_map" | "any" | "all" => Some(0),
        _ => None,
    }
}

pub(super) fn elixir(callee: &str) -> bool {
    let Some(("Enum", method)) = split_separator(callee) else {
        return false;
    };
    matches!(
        method,
        "each"
            | "map"
            | "flat_map"
            | "filter"
            | "reject"
            | "reduce"
            | "reduce_while"
            | "map_reduce"
            | "flat_map_reduce"
            | "find"
            | "find_value"
            | "any?"
            | "all?"
    )
}

pub(super) fn tree(extension: &str, callee: &str) -> bool {
    if extension == "php"
        && matches!(
            callee,
            "array_map" | "array_filter" | "array_reduce" | "array_walk"
        )
    {
        return true;
    }
    let Some((_, method)) = split_separator(callee) else {
        return false;
    };
    matches!(
        method,
        "each"
            | "each_with_index"
            | "forEach"
            | "map"
            | "flatMap"
            | "flat_map"
            | "filter"
            | "filter_map"
            | "find_each"
            | "select"
            | "reject"
            | "reduce"
            | "fold"
            | "where"
            | "expand"
            | "compactMap"
            | "mapNotNull"
            | "ForEach"
            | "Select"
            | "SelectMany"
            | "Where"
            | "Aggregate"
    )
}
