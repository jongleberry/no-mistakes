pub mod shaded {
    #[path = "root.rs"]
    pub mod seed;
    pub use self::seed::water as rain;
}
