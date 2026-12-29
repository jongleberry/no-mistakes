use super::{annotations, children, field, matches_test, Annotation, Framework, Node};

pub(super) fn has_test(
    node: Node<'_>,
    source: &str,
    imports: &[&str],
    framework: Framework,
) -> Option<bool> {
    let mut pending = vec![node];
    let mut seen = std::collections::BTreeSet::new();
    let mut result = Some(false);
    while let Some(class) = pending.pop() {
        if !seen.insert(class.id()) {
            continue;
        }
        for member in children(class)
            .filter(|n| n.kind() == "class_body")
            .flat_map(children)
        {
            match member.kind() {
                "method_declaration" | "function_declaration"
                    if matches_test(&annotations(member, source, imports), framework) =>
                {
                    return Some(true);
                }
                "class_declaration"
                    if framework != Framework::Junit4
                        && annotations(member, source, imports)
                            .iter()
                            .any(|(_, a)| *a == Annotation::Nested) =>
                {
                    pending.push(member);
                }
                _ => {}
            }
        }
        for clause in
            children(class).filter(|n| matches!(n.kind(), "superclass" | "delegation_specifiers"))
        {
            for ty in children(clause) {
                let name = source[ty.byte_range()]
                    .split(['<', '('])
                    .next()
                    .unwrap_or_default()
                    .trim();
                if name == "Object" || name == "Any" {
                    continue;
                }
                let base = std::iter::successors(class.parent(), Node::parent).find_map(|scope| {
                    children(scope).find(|n| {
                        n.kind() == "class_declaration" && field(*n, "name", source) == name
                    })
                });
                if let Some(base) = base {
                    pending.push(base);
                } else {
                    result = None;
                }
            }
        }
    }
    result
}
