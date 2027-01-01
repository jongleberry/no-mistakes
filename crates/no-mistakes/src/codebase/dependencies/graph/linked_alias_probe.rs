thread_local! {
    pub(super) static DIRECTORY_SORTS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}
