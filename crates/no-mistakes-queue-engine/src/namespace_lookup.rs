use crate::extract::FileFacts;

#[derive(Clone, Debug)]
pub(crate) enum NamespaceLookup {
    Direct,
    Nested,
    Named(String),
}

impl NamespaceLookup {
    pub(crate) fn computed(direct: bool) -> Self {
        if direct {
            Self::Direct
        } else {
            Self::Nested
        }
    }
    pub(crate) fn may_reach_queue(&self, file: &FileFacts) -> bool {
        let namespaces = &file.forwarding.queue_namespaces;
        match self {
            // A single property access can select a namespace, never a queue inside it.
            Self::Direct => !file.queue_exports.is_empty(),
            Self::Nested => !file.queue_exports.is_empty() || !namespaces.is_empty(),
            Self::Named(name) => namespaces.contains(name),
        }
    }
}
