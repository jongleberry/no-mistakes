use super::{children, AllowKind, Cases, Node};

/// RSpec reads the final metadata hash. A later assignment to the same
/// key wins, and an unknown key or hash merge may override an earlier flag.
pub(super) fn inspect(call: Node<'_>, source: &str, cases: &mut Cases) {
    let Some(args) = call.child_by_field_name("arguments") else {
        return;
    };
    let Some(last) = children(args).rfind(|n| !n.is_extra()) else {
        return;
    };
    let hash = if last.kind() == "hash" { last } else { args };
    let mut seen = Vec::new();
    for pair in children(hash).rev() {
        if pair.is_extra() {
            continue;
        }
        if pair.kind() == "simple_symbol" && Some(pair) != children(args).next() {
            let name = source[pair.byte_range()].trim_start_matches(':');
            if matches!(name, "skip" | "pending") && !seen.contains(&name) {
                cases.skip(pair.start_position().row + 1, AllowKind::Skip, name);
                return;
            }
            continue;
        }
        let Some(key) = pair.child_by_field_name("key") else {
            break;
        };
        if !matches!(key.kind(), "hash_key_symbol" | "simple_symbol") {
            break;
        }
        let name = source[key.byte_range()].trim_start_matches(':');
        if !matches!(name, "skip" | "pending") || seen.contains(&name) {
            continue;
        }
        seen.push(name);
        if pair
            .child_by_field_name("value")
            .is_some_and(|v| matches!(v.kind(), "true" | "string"))
        {
            cases.skip(pair.start_position().row + 1, AllowKind::Skip, name);
            break;
        }
    }
}
