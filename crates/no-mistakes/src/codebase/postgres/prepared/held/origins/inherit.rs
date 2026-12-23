//! What a nested module takes from its parent through `use super::…`.

use super::{Item, Origins, UseTree};

impl Origins {
    pub(in super::super) fn nested(items: &[Item], parent: &Origins) -> Self {
        let mut index = Self::new(items);
        for item in items {
            let Item::Use(import) = item else { continue };
            let UseTree::Path(path) = &import.tree else {
                continue;
            };
            if path.ident == "super" {
                index.inherit(&path.tree, parent);
            }
        }
        index
    }

    fn inherit(&mut self, tree: &UseTree, parent: &Origins) {
        match tree {
            UseTree::Group(group) => {
                for item in &group.items {
                    self.inherit(item, parent);
                }
            }
            UseTree::Glob(_) => {
                self.pools.extend(parent.pools.iter().cloned());
                self.permits.inherit(&parent.permits, None);
            }
            UseTree::Name(name) => {
                let name = name.ident.to_string();
                if parent.pools.contains(&name) {
                    self.pools.insert(name.clone());
                }
                self.permits.inherit(&parent.permits, Some(&name));
            }
            _ => {}
        }
    }
}
