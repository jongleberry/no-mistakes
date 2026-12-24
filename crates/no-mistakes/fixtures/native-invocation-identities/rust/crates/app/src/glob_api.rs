pub struct GlobClient;

impl GlobClient {
    pub fn new() -> Self {
        Self
    }
}

impl crate::glob_api::GlobClient {
    pub fn make_from_qualified_impl() -> Self {
        Self::new()
    }
}

pub fn helper() {}
