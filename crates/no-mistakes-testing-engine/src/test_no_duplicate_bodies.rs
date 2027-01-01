pub use crate::test_no_skips::is_native_source as is_native_test_source;

#[derive(Debug, Default, serde::Deserialize)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
pub struct Options {
    #[serde(deserialize_with = "crate::test_no_skips::python_bases")]
    pub python_test_bases: Vec<String>,
}

#[derive(Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct Segment {
    pub tokens: Vec<u8>,
    pub syntax: Vec<u64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TestSpan {
    pub outer_start: u32,
    pub outer_end: u32,
    pub body_start: u32,
    pub body_end: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ReportedTest {
    pub file: std::sync::Arc<str>,
    pub span: TestSpan,
}

pub struct TestBody {
    pub line: usize,
    pub column: usize,
    pub span: TestSpan,
    pub title: Option<String>,
    pub suite: Option<u32>,
    // An inherited declaration can run in several classes, even in other files.
    pub collecting_classes: Vec<(std::path::PathBuf, u32)>,
    pub segments: Vec<Segment>,
    pub expression: bool,
}

pub mod baseline {
    use dashmap::DashMap;
    use std::path::PathBuf;
    use std::sync::{Arc, OnceLock};

    pub struct ProjectLocation {
        pub display: String,
        pub key: String,
        pub root: PathBuf,
    }

    #[derive(Clone)]
    pub struct Identity {
        pub project: Option<Arc<ProjectLocation>>,
        pub fingerprint: String,
    }

    type FindingKey = (String, usize, String);

    #[derive(Default)]
    pub struct Identities(OnceLock<DashMap<FindingKey, Identity>>);

    impl Identities {
        pub fn get(&self, file: &str, line: usize, message: &str) -> Option<Identity> {
            self.0
                .get()?
                .get(&(file.into(), line, message.into()))
                .map(|entry| entry.value().clone())
        }

        pub fn insert(&self, key: FindingKey, identity: Identity) {
            self.0
                .get_or_init(DashMap::new)
                .entry(key)
                .or_insert(identity);
        }
    }
}
