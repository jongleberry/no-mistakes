use syn::{ext::IdentExt, Ident, UseTree};

pub(super) fn walk(
    tree: &UseTree,
    prefix: &mut Vec<String>,
    record: &mut impl FnMut(&[String], &str),
) -> bool {
    match tree {
        UseTree::Path(path) => {
            prefix.push(path.ident.unraw().to_string());
            let glob = walk(&path.tree, prefix, record);
            prefix.pop();
            glob
        }
        UseTree::Name(name) => {
            leaf(prefix, &name.ident, &name.ident, record);
            false
        }
        UseTree::Rename(rename) => {
            leaf(prefix, &rename.ident, &rename.rename, record);
            false
        }
        UseTree::Group(group) => {
            let mut glob = false;
            for entry in &group.items {
                glob |= walk(entry, prefix, record);
            }
            glob
        }
        UseTree::Glob(_) => true,
    }
}

fn leaf(
    prefix: &mut Vec<String>,
    name: &Ident,
    local: &Ident,
    record: &mut impl FnMut(&[String], &str),
) {
    if name == "self" {
        if local == "self" {
            if let Some(name) = prefix.last() {
                record(prefix, name);
            }
        } else {
            record(prefix, &local.unraw().to_string());
        }
    } else {
        prefix.push(name.unraw().to_string());
        record(prefix, &local.unraw().to_string());
        prefix.pop();
    }
}
