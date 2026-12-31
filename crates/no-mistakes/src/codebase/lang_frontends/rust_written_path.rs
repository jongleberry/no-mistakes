use super::name;

/// Capture the scope of the spelling, which can differ from the call's scope.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
#[doc(hidden)]
pub struct Written {
    pub scope: Vec<String>,
    pub block: Option<(usize, usize)>,
    pub segments: Vec<String>,
    pub absolute: bool,
    pub import: bool,
}

impl Written {
    pub fn path(&self, path: &syn::Path) -> Self {
        Self {
            segments: path.segments.iter().map(|s| name(&s.ident)).collect(),
            absolute: path.leading_colon.is_some(),
            ..self.clone()
        }
    }
}

// Module numbers belong to one request's Rust name index.
pub(crate) type Origin = (usize, String);
