use super::text;
use tree_sitter::Node;

pub(super) fn supports_single_target_root(root: Node<'_>, source: &str) -> bool {
    let mut cursor = root.walk();
    let directive = root
        .named_children(&mut cursor)
        .filter(|node| node.kind() == "comment")
        .find_map(|comment| {
            let directive = text(comment, source)?;
            let version = parse_directive(directive)?;
            let prefix = &source[..comment.start_byte()];
            let on_own_line = prefix.rsplit('\n').next()?.trim().is_empty();
            on_own_line.then_some((version, prefix.trim().is_empty()))
        });
    directive
        .is_some_and(|(version, is_leading)| version >= if is_leading { (5, 9) } else { (6, 0) })
}

fn parse_directive(comment: &str) -> Option<(u32, u32)> {
    let (label, version) = comment.strip_prefix("//")?.split_once(':')?;
    if !label
        .trim_start()
        .eq_ignore_ascii_case("swift-tools-version")
    {
        return None;
    }
    let specifier = version.split(';').next()?.trim();
    let mut parts = specifier.split('.');
    let major = parts.next()?.parse().ok()?;
    let minor = parts.next()?.parse().ok()?;
    if let Some(patch) = parts.next() {
        patch.parse::<u32>().ok()?;
    }
    parts.next().is_none().then_some((major, minor))
}
