use tree_sitter::Node;

/// Longer ranges are left uncounted, so that counting stays quick.
const MOST_ROUNDS: usize = 1000;

/// How often a `for` loop over a literal list runs. `None` when Bash may split
/// or expand a word, and for `select`, which asks until it is told to stop.
pub(super) fn of(node: Node<'_>, source: &str) -> Option<usize> {
    let mut cursor = node.walk();
    let kinds: Vec<&str> = node
        .children(&mut cursor)
        .map(|child| child.kind())
        .collect();
    if kinds.first() != Some(&"for") || !kinds.contains(&"in") {
        return None;
    }
    let mut cursor = node.walk();
    let words = node.children_by_field_name("value", &mut cursor);
    let rounds: usize = words
        .map(|word| values(word, source))
        .sum::<Option<usize>>()?;
    (rounds <= MOST_ROUNDS).then_some(rounds)
}

fn values(word: Node<'_>, source: &str) -> Option<usize> {
    let text = &source[word.byte_range()];
    // GitHub replaces the expression before Bash reads the word.
    if text.contains("${{") {
        return None;
    }
    let mut cursor = word.walk();
    match word.kind() {
        "number" | "raw_string" | "ansi_c_string" => Some(1),
        "word" => (!text.contains(['*', '?', '[', '{'])).then_some(1),
        // `"$@"` and `"${list[@]}"` give a word for each item, `"@scope/a"` one.
        "string" => (!text.contains('@') || !text.contains('$')).then_some(1),
        "concatenation" => word
            .children(&mut cursor)
            .all(|part| values(part, source) == Some(1))
            .then_some(1),
        "brace_expression" => range(text),
        _ => None,
    }
}

/// `{1..5}`
fn range(text: &str) -> Option<usize> {
    let (first, last) = text
        .strip_prefix('{')?
        .strip_suffix('}')?
        .split_once("..")?;
    let (first, last): (i32, i32) = (first.parse().ok()?, last.parse().ok()?);
    usize::try_from(first.abs_diff(last)).ok()?.checked_add(1)
}
