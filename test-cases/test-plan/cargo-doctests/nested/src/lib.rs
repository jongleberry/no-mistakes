pub fn outer() {
    /// ```
    /// assert!(true);
    /// ```
    struct Inner;
}

const _: () = {
    /// ```
    /// assert!(true);
    /// ```
    struct Hidden;
};
