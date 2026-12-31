impl CargoPlanView {
    #[doc(hidden)]
    pub fn doctest_roots(&self) -> &PathSet {
        &self.doctest_roots
    }

    #[doc(hidden)]
    pub fn scoped_test_file_count(&self) -> usize {
        self.unfiltered_discovered
            .tests
            .iter()
            .chain(&self.doctest_roots)
            .collect::<FxHashSet<_>>()
            .len()
    }
}
