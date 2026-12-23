use config::config;
use serde_json::{self, Value};
use serde_json::*;
use self as this_module;
use self::inline_glob::self::*;
use self::transitive_private_user::*;
use self::transitive_public_user::*;
use self::inline_glob::*;
use {config::config as bare_config};

use crate::glob_api::*;
use crate::glob_api::{self as glob_alias};
use crate::glob_left::*;
use crate::glob_right::*;
use crate::safe_api::self as dotted_api_alias;
use crate::safe_api::{self as api_alias};
use crate::{safe_api::{run as nested_safe_run}};
use glob_alias::*;

mod config;
mod transitive_private_user;
mod transitive_public_user;
mod transitive_source;

mod inline_glob {
    pub fn inline_helper() {}

    pub fn inline_dotted_helper() {}
}

pub struct SelfClient;

impl SelfClient {
    pub fn new() -> Self {
        Self
    }

    pub fn make() -> Self {
        Self::new()
    }

    pub fn make_generic<T>() -> Self {
        Self::new()
    }

    pub fn make_turbofish() -> Self {
        Self::make_generic::<()>()
    }

    pub fn ping(&self) {}

    pub fn make_with_annotated_receiver() {
        let client: Self = Self::new();
        client.ping();
    }

    pub fn make_in_closure() -> Self {
        let make = || Self::new();
        make()
    }

    pub fn make_in_macro() {
        let _ = vec![Self::new()];
    }

    pub fn nested_self_scope() {
        fn nested() {
            Self::new();
        }
        nested();
    }
}

pub fn calls_config_import() {
    config();
}

pub fn calls_config_path() {
    config::config();
}

pub fn parses_with_self_import(text: &str) -> Option<Value> {
    let value: Value = serde_json::from_str(text).ok()?;
    Some(value)
}

pub fn calls_self_as_alias() {
    api_alias::run();
}

pub fn calls_dotted_self_alias() {
    dotted_api_alias::run();
}

pub fn calls_unique_glob() {
    helper();
}

pub fn calls_glob_type() {
    GlobClient::new();
}

pub fn calls_ambiguous_glob() {
    duplicate();
}

pub fn calls_missing_glob() {
    missing_helper();
}

pub fn calls_unresolved_glob() {
    use crate::missing_module::*;
    missing_helper();
}

pub fn glob_shadowed_by_parameter(helper: fn()) {
    helper();
}

pub fn calls_external_glob(text: &str) -> Option<Value> {
    let value: Value = from_str(text).ok()?;
    Some(value)
}

pub fn calls_inline_glob() {
    inline_helper();
}

pub fn calls_private_transitive_glob() {
    private_forwarded_helper();
}

pub fn calls_public_glob_reexport() {
    public_forwarded_helper();
}

pub fn calls_dotted_self_glob() {
    inline_dotted_helper();
}

pub fn calls_named_import_shadow() {
    use crate::glob_left::duplicate;
    duplicate();
}

pub fn calls_local_function_shadow() {
    fn helper() {}
    helper();
}

pub fn calls_bare_list_alias() {
    bare_config();
}

pub fn calls_nested_scoped_alias() {
    nested_safe_run();
}

pub fn calls_self_module_alias() {
    this_module::parent_helper();
}

pub trait TraitSelfMake {
    fn trait_new() -> Self;

    fn trait_make() -> Self
    where
        Self: Sized,
    {
        Self::trait_new()
    }
}

pub trait QualifiedMake {
    fn qualified_make() -> Self;
}

impl QualifiedMake for SelfClient {
    fn qualified_make() -> Self {
        Self::new()
    }
}

pub fn calls_qualified_path() -> SelfClient {
    <SelfClient as QualifiedMake>::qualified_make()
}

pub fn glob_after_return() {
    return;
    helper();
}

fn parent_helper() {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn runs_parent_helper() {
        parent_helper();
    }

    mod nested {
        use super::super::*;

        pub fn runs_nested_parent_helper() {
            parent_helper();
        }
    }
}
