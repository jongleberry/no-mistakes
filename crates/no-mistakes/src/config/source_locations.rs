//! Best-effort authored locations. This metadata never decides config validity.
use std::collections::BTreeMap;
use std::path::Path;

mod json;
mod yaml;

pub(crate) use no_mistakes_rule_kernel::validate_options::{ConfigPath, Segment};

pub(crate) struct ConfigLocations {
    nodes: Vec<Node>,
}

struct Node {
    line: usize,
    kind: Kind,
}

struct Property {
    key_line: usize,
    value: usize,
}

enum Kind {
    Scalar(String),
    Mapping(BTreeMap<String, Property>),
    Sequence(Vec<usize>),
    Alias(usize),
}

impl ConfigLocations {
    pub(crate) fn parse(source: &str, path: &Path) -> Option<Self> {
        match path.extension()?.to_str()? {
            "yaml" | "yml" => yaml::parse(source),
            "json" => json::parse(source, false),
            "jsonc" => json::parse(source, true),
            _ => None,
        }
    }

    pub(crate) fn line(&self, path: &ConfigPath) -> Option<usize> {
        let mut id = 0;
        let mut line = self.nodes.first()?.line;
        let mut alias_line = None;
        for segment in path.as_slice() {
            id = self.resolve(id, &mut alias_line)?;
            let node = &self.nodes[id];
            match (segment, &node.kind) {
                (Segment::Key(key), Kind::Mapping(properties)) => {
                    let property = properties.get(key)?;
                    line = property.key_line;
                    id = property.value;
                }
                (Segment::Index(index), Kind::Sequence(children)) => {
                    id = *children.get(*index)?;
                    line = self.nodes[id].line;
                }
                // StringOrList deserialization exposes a scalar as its first item.
                (Segment::Index(0), Kind::Scalar(_)) => line = node.line,
                _ => return None,
            }
        }
        self.resolve(id, &mut alias_line)?;
        Some(alias_line.unwrap_or(line))
    }

    /// The line of the first scalar item equal to `value` in the list at `path`.
    pub(crate) fn item_line(&self, path: &ConfigPath, value: &str) -> Option<usize> {
        (0..)
            .map_while(|index| {
                let item = path.clone().index(index);
                let line = self.line(&item)?;
                Some((line, self.scalar(&item)))
            })
            .find_map(|(line, scalar)| (scalar == Some(value)).then_some(line))
    }

    fn scalar(&self, path: &ConfigPath) -> Option<&str> {
        let mut id = 0;
        for segment in path.as_slice() {
            id = self.resolve(id, &mut None)?;
            id = match (segment, &self.nodes[id].kind) {
                (Segment::Key(key), Kind::Mapping(properties)) => properties.get(key)?.value,
                (Segment::Index(index), Kind::Sequence(children)) => *children.get(*index)?,
                _ => return None,
            };
        }
        match &self.nodes[self.resolve(id, &mut None)?].kind {
            Kind::Scalar(text) => Some(text),
            _ => None,
        }
    }

    fn resolve(&self, mut id: usize, alias_line: &mut Option<usize>) -> Option<usize> {
        // Bound alias traversal even for recursive anchors; never expand subtrees.
        for _ in 0..self.nodes.len() {
            let node = self.nodes.get(id)?;
            if let Kind::Alias(target) = node.kind {
                alias_line.get_or_insert(node.line);
                id = target;
            } else {
                return Some(id);
            }
        }
        None
    }
}

#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
mod tests;
