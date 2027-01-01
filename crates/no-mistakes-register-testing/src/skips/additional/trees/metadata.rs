use super::{children, AllowKind, Cases, Node};

pub(super) fn blockless(call: Node<'_>) -> bool {
    call.child_by_field_name("block").is_none()
        && call.child_by_field_name("arguments").is_some_and(|args| {
            children(args).any(|arg| {
                !arg.is_extra()
                    && !matches!(
                        arg.kind(),
                        "pair" | "hash_splat_argument" | "block_argument"
                    )
            }) && !children(args).any(|arg| arg.kind() == "block_argument")
        })
}

#[derive(Clone, Copy, Default)]
enum Flag {
    #[default]
    Off,
    On(usize),
    Unknown,
}

fn literal(value: Node<'_>) -> Option<bool> {
    match value.kind() {
        "false" | "nil" => Some(false),
        "true" | "string" | "chained_string" | "simple_symbol" | "delimited_symbol" | "integer"
        | "float" | "complex" | "rational" | "character" | "regex" | "range" | "array" | "hash"
        | "string_array" | "symbol_array" | "lambda" => Some(true),
        "parenthesized_statements" => children(value).last().and_then(literal),
        "unary"
            if children(value).any(|n| matches!(n.kind(), "integer" | "float"))
                && value
                    .child_by_field_name("operator")
                    .is_some_and(|op| matches!(op.kind(), "-" | "+")) =>
        {
            Some(true)
        }
        _ => None,
    }
}

#[derive(Default)]
struct Metadata {
    skip: Flag,
    pending: Flag,
}

impl Metadata {
    fn set(&mut self, key: &str, value: Flag) {
        match key {
            "skip" => self.skip = value,
            "pending" => self.pending = value,
            _ => {}
        }
    }

    fn opaque(&mut self) {
        self.skip = Flag::Unknown;
        self.pending = Flag::Unknown;
    }

    // Apply writes in order. A splat may override either key, but explicit
    // keys after it can still establish a definite result.
    fn apply(&mut self, node: Node<'_>, source: &str) {
        match node.kind() {
            "hash" => {
                for entry in children(node) {
                    self.apply(entry, source);
                }
            }
            "hash_splat_argument" => {
                if let Some(hash) = children(node).find(|n| n.kind() == "hash") {
                    self.apply(hash, source);
                } else {
                    self.opaque();
                }
            }
            "simple_symbol" => self.set(
                source[node.byte_range()].trim_start_matches(':'),
                Flag::On(node.start_position().row + 1),
            ),
            "pair" => {
                let Some(key) = node.child_by_field_name("key") else {
                    return;
                };
                if !matches!(key.kind(), "hash_key_symbol" | "simple_symbol") {
                    if literal(key).is_none() || key.kind() == "delimited_symbol" {
                        self.opaque();
                    }
                    return;
                }
                let value = match node.child_by_field_name("value").and_then(literal) {
                    Some(true) => Flag::On(node.start_position().row + 1),
                    Some(false) => Flag::Off,
                    None => Flag::Unknown,
                };
                self.set(source[key.byte_range()].trim_start_matches(':'), value);
            }
            _ => {}
        }
    }
}

pub(super) fn inspect(call: Node<'_>, source: &str, cases: &mut Cases) {
    let Some(args) = call.child_by_field_name("arguments") else {
        return;
    };
    let mut metadata = Metadata::default();
    let mut args = children(args).filter(|n| !n.is_extra() && n.kind() != "block_argument");
    // The first positional argument is the description, even when it is a symbol.
    if let Some(first) = args.next() {
        if matches!(first.kind(), "pair" | "hash_splat_argument") {
            metadata.apply(first, source);
        }
    }
    for arg in args {
        metadata.apply(arg, source);
    }
    match (metadata.skip, metadata.pending) {
        (Flag::On(line), _) => cases.skip(line, AllowKind::Skip, "skip"),
        (_, Flag::On(line)) => cases.skip(line, AllowKind::Skip, "pending"),
        (Flag::Off, Flag::Off) => {}
        _ => {
            cases.skip_gaps.insert(call.start_position().row+1,
                "Cannot determine RSpec skip or pending metadata. Check the final values after hash expansion.");
        }
    }
}
