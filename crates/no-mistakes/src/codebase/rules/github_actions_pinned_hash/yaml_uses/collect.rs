use super::{push_use, ActionUse, Document};
use crate::codebase::yaml_document::Kind;
use crate::fx::FxHashSet;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Place {
    Root,
    Runs,
    Jobs,
    Job,
    Steps,
    Step,
}

pub(super) fn collect_uses(doc: &Document, source_lines: &[&str]) -> Vec<ActionUse> {
    let mut out = Vec::new();
    let mut active = FxHashSet::default();
    for &root in doc.roots() {
        collect_in(
            doc,
            source_lines,
            root,
            Place::Root,
            None,
            &mut out,
            &mut active,
        );
    }
    out
}

/// Job `uses` and step `uses` only (plus snippet fixtures with a root sequence or root `uses`).
/// Inputs under `with`, `env`, and `strategy.matrix` are not action references.
fn collect_in(
    doc: &Document,
    source_lines: &[&str],
    id: usize,
    place: Place,
    inherited_line: Option<usize>,
    out: &mut Vec<ActionUse>,
    active: &mut FxHashSet<usize>,
) {
    let node = doc.resolved_id(id);
    if !active.insert(node) {
        return;
    }
    let alias_line = inherited_line.or_else(|| doc.is_alias(id).then(|| doc.nodes[id].line));
    match &doc.resolved(id).kind {
        Kind::Mapping(children) => {
            if matches!(place, Place::Root | Place::Job | Place::Step) {
                for pair in children.as_chunks::<2>().0 {
                    if doc.key(pair[0]) == Some("uses") {
                        push_use(doc, source_lines, pair[0], pair[1], alias_line, out);
                    }
                }
            }
            for pair in children.as_chunks::<2>().0 {
                let key = doc.key(pair[0]);
                let next = match (place, key) {
                    (Place::Root, Some("jobs")) => Some(Place::Jobs),
                    (Place::Root, Some("runs")) => Some(Place::Runs),
                    (Place::Root | Place::Runs | Place::Job, Some("steps")) => Some(Place::Steps),
                    (Place::Step, Some("parallel")) => Some(Place::Steps),
                    (Place::Jobs, _) => Some(Place::Job),
                    _ => None,
                };
                if let Some(next_place) = next {
                    collect_in(
                        doc,
                        source_lines,
                        pair[1],
                        next_place,
                        alias_line,
                        out,
                        active,
                    );
                }
            }
        }
        Kind::Sequence(items) => {
            if matches!(place, Place::Root | Place::Steps) {
                for &item in items {
                    collect_in(
                        doc,
                        source_lines,
                        item,
                        Place::Step,
                        alias_line,
                        out,
                        active,
                    );
                }
            }
        }
        _ => {}
    }
    active.remove(&node);
}
