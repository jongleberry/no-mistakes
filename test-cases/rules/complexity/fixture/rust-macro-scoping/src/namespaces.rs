use tokio::select;
use self::helpers::select;

mod helpers {
    pub async fn select() {}
}

async fn function_namespace_import() {
    select! { _ = first() => (), _ = second() => () }
}

mod also_a_macro {
    use tokio::select;
    use self::helpers::select;

    mod helpers {
        pub async fn select() {}

        macro_rules! select {
            ($($tokens:tt)*) => { 0 };
        }
    }

    async fn function_and_macro_import() {
        select! { _ = first() => (), _ = second() => () }
    }
}

mod unseen_target {
    use tokio::select;
    use elsewhere::select;

    async fn target_not_in_file() {
        select! { _ = first() => (), _ = second() => () }
    }
}

mod file_target {
    use tokio::select;
    use self::detached::select;

    mod detached;

    async fn target_in_file_module() {
        select! { _ = first() => (), _ = second() => () }
    }
}

mod relative_paths {
    use tokio::select;
    use super::helpers::select;

    async fn super_function_import() {
        select! { _ = first() => (), _ = second() => () }
    }

    mod deeper {
        use tokio::select;
        use super::super::helpers::select;

        async fn super_super_function_import() {
            select! { _ = first() => (), _ = second() => () }
        }
    }
}

// `crate::` names the crate root, not this file, so it stays ambiguous.
mod crate_path {
    use tokio::select;
    use crate::helpers::select;

    async fn crate_root_import() {
        select! { _ = first() => (), _ = second() => () }
    }
}

mod reexported_macro {
    use serde_json::json;
    use self::helpers::json;

    mod helpers {
        pub fn json() {}
        pub(crate) use custom_json as json;
    }

    fn function_and_reexported_macro(ok: bool) -> i32 {
        json!({"value": if ok { 1 } else { 2 }})
    }
}

mod glob_reexport {
    use serde_json::json;
    use self::helpers::json;

    mod helpers {
        pub fn json() {}
        pub use other::*;
    }

    fn function_and_glob_reexport(ok: bool) -> i32 {
        json!({"value": if ok { 1 } else { 2 }})
    }
}

mod cfg_alternatives {
    use serde_json::json;
    use self::helpers::json;

    #[cfg(unix)]
    mod helpers {
        pub(crate) use custom_json as json;
    }

    #[cfg(not(unix))]
    mod helpers {
        pub fn json() {}
    }

    fn conditional_modules(ok: bool) -> i32 {
        json!({"value": if ok { 1 } else { 2 }})
    }
}
