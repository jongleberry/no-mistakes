use serde::{Deserialize, Serialize};
use std::sync::Arc;

/// Different package routes frequently pass through the same files. Keep the
/// displayed name once per visited node, even when the route itself is unique.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct PathNode(Arc<String>);

impl From<String> for PathNode {
    fn from(value: String) -> Self {
        Self(Arc::new(value))
    }
}

impl std::ops::Deref for PathNode {
    type Target = String;

    fn deref(&self) -> &String {
        &self.0
    }
}

impl std::borrow::Borrow<str> for PathNode {
    fn borrow(&self) -> &str {
        self.as_str()
    }
}

impl std::fmt::Display for PathNode {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self)
    }
}

impl PartialEq<&str> for PathNode {
    fn eq(&self, other: &&str) -> bool {
        self.as_str() == *other
    }
}

impl PartialEq<str> for PathNode {
    fn eq(&self, other: &str) -> bool {
        self.as_str() == other
    }
}
