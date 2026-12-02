use super::{push_use, ActionUse, Document};
use crate::codebase::yaml_document::Kind;
use crate::fx::FxHashSet;

const ALIAS_EXPANSION_ALLOWANCE: usize = 100_000;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Place {
    Root,
    Runs,
    Jobs,
    Job,
    Steps,
    Step,
}

#[cfg(test)]
pub(super) fn collect_uses<'doc>(
    doc: &'doc Document,
    source_lines: &[&str],
) -> (Vec<ActionUse<'doc>>, Vec<usize>) {
    collect_uses_from_root(doc, 0, source_lines)
}

pub(super) fn collect_uses_from_root<'doc>(
    doc: &'doc Document,
    start_root: usize,
    source_lines: &[&str],
) -> (Vec<ActionUse<'doc>>, Vec<usize>) {
    let mut walker = Walker {
        doc,
        source_lines,
        active: FxHashSet::default(),
        actions: Vec::new(),
        remaining: 0,
        limited: false,
    };
    let mut incomplete = Vec::new();
    let mut expansion_remaining = ALIAS_EXPANSION_ALLOWANCE;
    for (index, &root) in doc.roots().iter().enumerate().skip(start_root) {
        let end = doc
            .roots()
            .get(index + 1)
            .copied()
            .unwrap_or(doc.nodes.len());
        let authored_allowance = end.saturating_sub(root).saturating_mul(4);
        walker.remaining = authored_allowance.saturating_add(expansion_remaining);
        walker.limited = false;
        walker.visit(root, Place::Root, None);
        // A document spends the shared expansion allowance only after its own allowance.
        expansion_remaining = expansion_remaining.min(walker.remaining);
        if walker.limited {
            incomplete.push(doc.nodes[root].line);
        }
    }
    (walker.actions, incomplete)
}

struct Walker<'doc, 'lines> {
    doc: &'doc Document,
    source_lines: &'lines [&'lines str],
    active: FxHashSet<usize>,
    actions: Vec<ActionUse<'doc>>,
    remaining: usize,
    limited: bool,
}

impl Walker<'_, '_> {
    fn visit(&mut self, id: usize, place: Place, inherited_line: Option<usize>) {
        if self.remaining == 0 || self.active.len() == 256 {
            self.limited = true;
            return;
        }
        let doc = self.doc;
        let node = doc.resolved_id(id);
        let kind = &doc.nodes[node].kind;
        let child_count = match kind {
            Kind::Mapping(children) | Kind::Sequence(children) => children.len(),
            _ => 0,
        };
        let Some(remaining) = self.remaining.checked_sub(child_count + 1) else {
            self.remaining = 0;
            self.limited = true;
            return;
        };
        self.remaining = remaining;
        if !self.active.insert(node) {
            return;
        }
        let alias_line = inherited_line.or_else(|| doc.is_alias(id).then(|| doc.nodes[id].line));
        match kind {
            Kind::Mapping(children) => {
                let in_flow_mapping = doc.nodes[node].flow;
                if matches!(place, Place::Root | Place::Job | Place::Step) {
                    for pair in children.as_chunks::<2>().0 {
                        if doc.key(pair[0]) == Some("uses") {
                            push_use(
                                doc,
                                self.source_lines,
                                pair[0],
                                pair[1],
                                in_flow_mapping,
                                alias_line,
                                &mut self.actions,
                            );
                        }
                    }
                }
                for pair in children.as_chunks::<2>().0 {
                    let key = doc.key(pair[0]);
                    let next = match (place, key) {
                        (Place::Root, Some("jobs")) => Some(Place::Jobs),
                        (Place::Root, Some("runs")) => Some(Place::Runs),
                        (Place::Root | Place::Runs | Place::Job, Some("steps")) => {
                            Some(Place::Steps)
                        }
                        (Place::Step, Some("parallel")) => Some(Place::Steps),
                        (Place::Jobs, _) => Some(Place::Job),
                        _ => None,
                    };
                    if let Some(next_place) = next {
                        self.visit(pair[1], next_place, alias_line);
                    }
                }
            }
            Kind::Sequence(items) => {
                if matches!(place, Place::Root | Place::Steps) {
                    for &item in items {
                        self.visit(item, Place::Step, alias_line);
                    }
                }
            }
            _ => {}
        }
        self.active.remove(&node);
    }
}

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod tests;
