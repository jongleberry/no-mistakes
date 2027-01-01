thread_local! {
    #[doc(hidden)]
    pub static BROAD: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

macro_rules! reject_broad_control {
    () => {
        if $crate::codebase::check_facts::sql_scope::work_tests::BROAD.with(std::cell::Cell::get) {
            return false;
        }
    };
}

macro_rules! record_seed_check {
    () => {
        if let Some(observer) = $crate::diagnostics::current() {
            observer.increment("sql_scope.seed_checks", 1);
        }
    };
}

macro_rules! record_sql_delegation {
    () => {
        if let Some(observer) = $crate::diagnostics::current() {
            observer.increment("sql_scope.single_delegations", 1);
        }
    };
}
