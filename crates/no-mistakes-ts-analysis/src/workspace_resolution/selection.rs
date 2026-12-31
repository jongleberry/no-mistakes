fn select_package_target<'a>(
    value: &'a serde_json::Value,
    internal: bool,
    applies: &impl Fn(&String) -> bool,
) -> PackageTarget<'a> {
    use PackageTarget::{Blocked, Invalid, Selected, Unmatched};
    match value {
        serde_json::Value::String(path) if valid_target(path, internal) => Selected(path),
        serde_json::Value::Null => Blocked,
        serde_json::Value::Array(items) if items.is_empty() => Blocked,
        serde_json::Value::Array(items) => {
            let mut last = Unmatched;
            for item in items {
                match select_package_target(item, internal, applies) {
                    Unmatched => {}
                    result @ Selected(_) => return result,
                    result => last = result,
                }
            }
            last
        }
        serde_json::Value::Object(map) => {
            for (key, item) in map {
                if applies(key) {
                    let result = select_package_target(item, internal, applies);
                    if result != Unmatched {
                        return result;
                    }
                }
            }
            Unmatched
        }
        _ => Invalid,
    }
}
