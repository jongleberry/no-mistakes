mod private_use_ignored {
    use serde_json::json;
    use self::helpers::json;

    mod helpers {
        use custom_json as json;

        pub fn json() {}
    }

    // The parent cannot see the helper's private `use`: only the function is imported.
    fn private_use_of_macro_name(ok: bool) -> serde_json::Value {
        json!({"value": if ok { 1 } else { 2 }})
    }
}

mod public_use_kept {
    use serde_json::json;
    use self::helpers::json;

    mod helpers {
        pub(super) use custom_json as json;

        pub fn json() {}
    }

    fn restricted_pub_use(ok: bool) -> serde_json::Value {
        json!({"value": if ok { 1 } else { 2 }})
    }
}

mod ancestor_private_use_kept {
    use custom_json as json;

    pub fn json() {}

    mod child {
        use serde_json::json;
        use super::json;

        // A descendant sees its ancestor's private `use`.
        fn ancestor_private_use(ok: bool) -> serde_json::Value {
            json!({"value": if ok { 1 } else { 2 }})
        }
    }
}

mod absolute_path_kept {
    use serde_json::json;

    mod core {
        use custom_json as stringify;

        pub fn stringify() {}
    }

    // `::core` is the standard library, not the local module: not proven.
    fn absolute_path(ok: bool) -> serde_json::Value {
        use ::core::stringify as json;
        json!({"value": if ok { 1 } else { 2 }})
    }
}

mod opaque_parent_kept {
    use serde_json::json;
    use self::outer::inner::json;

    #[cfg(unix)]
    mod outer {
        pub mod inner {
            use custom_json as json;

            pub fn json() {}
        }
    }

    #[cfg(not(unix))]
    mod outer {
        pub mod inner {
            pub fn json() {}
        }
    }

    // Which `outer` is compiled is unknown: not proven.
    fn cfg_duplicated_parent(ok: bool) -> serde_json::Value {
        json!({"value": if ok { 1 } else { 2 }})
    }
}
