use super::{
    inferred::Factories,
    initializer::{value_type, Candidate},
    Node, Visibility,
};
impl<'a> Factories<'a> {
    pub(super) fn follow(
        &self,
        expr: Node<'a>,
        scope: Node<'a>,
        owner: usize,
        source: &str,
        member: &str,
        visibility: &mut Visibility,
    ) {
        let mut pending = vec![expr];
        let mut seen = std::collections::HashSet::new();
        while let Some(read) = pending.pop() {
            if !seen.insert(read.id()) {
                continue;
            }
            let key = &source[read.byte_range()];
            for (binding, candidate) in self.locals.get(key).into_iter().flatten() {
                if !visible(*binding, read, scope) {
                    continue;
                }
                match candidate {
                    Candidate::Branch(ty) => {
                        visibility.inferred.insert((ty.clone(), member.into()));
                    }
                    Candidate::Factory(method, awaited) => {
                        self.record_return(*method, *awaited, owner, source, member, visibility);
                    }
                    Candidate::Local(node, awaited) => {
                        for (binding, ty) in self
                            .declared
                            .get(&source[node.byte_range()])
                            .into_iter()
                            .flatten()
                        {
                            if visible(*binding, *node, scope) {
                                if let Some(ty) = value_type(*ty, source, *awaited) {
                                    visibility.inferred.insert((ty, member.into()));
                                }
                            }
                        }
                        pending.push(*node);
                    }
                }
            }
        }
    }
}
fn visible(binding: Node<'_>, read: Node<'_>, scope: Node<'_>) -> bool {
    if binding.end_byte() > read.start_byte() || !scope.byte_range().contains(&binding.start_byte())
    {
        return false;
    }
    let mut cursor = binding;
    while let Some(parent) = cursor.parent() {
        if matches!(parent.kind(), "block" | "compilation_unit") {
            return parent.byte_range().contains(&read.start_byte());
        }
        cursor = parent;
    }
    false
}
