use config::config;
use config::*;
use serde_json::{self, Value};
use gizmo::gizmo;
use self as this_module;
use self::transitive_private_user::*;
use self::transitive_public_user::*;
use self::inline_glob::*;
use self::restricted_target::*;
use {config::config as bare_config};

use crate::glob_api::*;
use crate::glob_private::*;
use crate::glob_reexport_private::*;
use crate::glob_alias_api::{self as glob_alias};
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
mod restricted_target;

mod inline_glob {
    pub fn inline_helper() {}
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

    pub fn make_with_unannotated_receiver() {
        let client = Self::new();
        client.ping();
    }

    pub fn make_with_chained_receiver() {
        Self::new().ping();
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

pub fn calls_config_glob() {
    config_helper();
}

pub fn calls_external_self_import() {
    gizmo::get();
    ::gizmo::get();
}

pub fn calls_external_self_import_value() {
    gizmo();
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

pub fn calls_inner_block_external_glob() {
    use serde_json::*;
    helper();
}

pub fn calls_inner_block_decided_glob() {
    use crate::glob_left::*;
    helper();
}

pub fn calls_crate_visible_glob() {
    crate_visible_helper();
}

pub fn calls_private_named_reexport() {
    privately_reexported_helper();
}

pub fn calls_external_glob(text: &str) -> Option<Value> {
    use serde_json::*;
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

pub fn calls_self_as_glob() {
    alias_only_helper();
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

    fn trait_boot()
    where
        Self: Sized,
    {
    }

    fn trait_make() -> Self
    where
        Self: Sized,
    {
        Self::trait_boot();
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

pub fn calls_super_visible_glob() {
    super_visible_helper();
}

pub fn calls_self_visible_glob() {
    self_visible_helper();
}

pub fn calls_private_glob_method() {
    GlobClient::hidden_method();
}

pub fn calls_path_restricted_glob() {
    path_restricted_helper();
}

pub fn calls_unrestricted_twin_glob() {
    unrestricted_twin();
}

pub fn calls_same_level_mixed_glob() {
    use crate::safe_api::*;
    use serde_json::*;

    run();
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
