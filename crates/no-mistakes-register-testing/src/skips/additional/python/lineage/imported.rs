use super::{BTreeMap, Classes, Index, Reader};
use std::path::Path;

impl<'a> Classes<'a> {
    pub(in super::super) fn new(index: &'a Index, path: &Path) -> Self {
        let mut classes = Self {
            index,
            path: path.to_owned(),
            local: BTreeMap::new(),
            loaded: BTreeMap::new(),
            output: Vec::new(),
            lexed: 0,
        };
        // Visit dependencies before subclasses without recursing on import chains.
        let mut seen = std::collections::BTreeSet::from([path]);
        let mut stack = vec![(path, false)];
        while let Some((current, ready)) = stack.pop() {
            if ready {
                classes.path = current.to_owned();
                let (source, module) = &index.modules[current];
                let mut reader = Reader::new(source, index, current, false);
                reader.declarations(&module.body, &mut classes, None);
                classes
                    .loaded
                    .insert(current.to_owned(), std::mem::take(&mut classes.local));
                continue;
            }
            if current != path {
                if !seen.insert(current) {
                    continue;
                }
                stack.push((current, true));
            }
            for base in &index.bases[current] {
                if let Some((parent, _)) = index.definition(base) {
                    if !seen.contains(parent.as_path()) {
                        stack.push((parent.as_path(), false));
                    }
                }
            }
        }
        classes.path = path.to_owned();
        classes
    }
}
