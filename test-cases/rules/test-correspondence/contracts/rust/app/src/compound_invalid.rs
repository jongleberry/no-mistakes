#[cfg(all(test, any(unix, windows)))]
mod checks {
    #[test]
    fn omits_subject() {}
}

mod alternative {
    #[cfg(any(test, unix))]
    mod checks {
        #[test]
        fn may_compile_outside_tests() {}
    }
}

#[cfg = "test"]
mod attribute_without_predicate {
    mod checks {}
}

#[cfg(all(test, not +))]
mod malformed_predicate {
    mod checks {}
}
