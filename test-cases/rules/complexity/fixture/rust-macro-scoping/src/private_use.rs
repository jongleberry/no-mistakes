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
