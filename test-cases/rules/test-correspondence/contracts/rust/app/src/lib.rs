pub const ENABLED: bool = true;

#[cfg(feature = "alternate")]
#[path = "alternate.rs"]
mod feature_api;

#[cfg(not(feature = "alternate"))]
mod feature_api;

#[cfg(test)]
mod feature_api_tests;

#[cfg(test)]
mod checks {
    use super::{self as subject, ENABLED};

    #[test]
    fn configured_inline_name() { assert_eq!(subject::ENABLED, ENABLED); }
}

mod catalog;

pub mod r#widget;

mod facade {
    pub use crate::r#widget::{self};
}

pub use crate::r#widget::aliased as api;

#[allow(unused_imports)]
fn unrelated() {
    use crate::catalog as api;
}

#[cfg(test)]
mod widget_tests;

mod bin {
    mod helper;
}

#[macro_export]
macro_rules! answer {
    () => { 42 };
}

mod folder;
