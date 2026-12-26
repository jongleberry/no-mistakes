pub mod shaded {
    #[path = "root.rs"]
    pub mod seed;
    pub use crate::canopy::shaded::seed::water as rain;
    pub use self::seed::water as mist;
}
