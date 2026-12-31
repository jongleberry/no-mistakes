macro_rules! documented {
    ($($item:item)*) => { $($item)* };
}

documented! {
    /// ```
    /// assert!(true);
    /// ```
    pub fn generated() {}
}
