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
    use crate::helpers::select;
    use super::helpers::select;

    async fn super_and_crate_function_imports() {
        select! { _ = first() => (), _ = second() => () }
    }
}
