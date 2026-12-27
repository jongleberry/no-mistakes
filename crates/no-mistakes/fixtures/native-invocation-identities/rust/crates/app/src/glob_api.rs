pub struct GlobClient;

impl GlobClient {
    pub fn new() -> Self {
        Self
    }

    fn hidden_method() {}
}

impl crate::glob_api::GlobClient {
    pub fn make_from_qualified_impl() -> Self {
        Self::new()
    }
}

pub fn helper() {}

pub fn qualified_make() {}

pub(crate) fn crate_visible_helper() {}

pub(super) fn super_visible_helper() {}

pub(self) fn self_visible_helper() {}

pub struct Wrapper<T>(T);

impl<T> Wrapper<T> {
    fn helper(value: T) -> T {
        value
    }

    fn new(value: T) -> Self {
        Self(value)
    }

    pub fn make(value: T) -> Self {
        Self::new(Self::helper(value))
    }
}
