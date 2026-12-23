pub mod cart;
pub mod catalog;
pub mod checkout;
pub mod currency;
pub mod discounts;
mod labels;
mod limits;
mod mutual;
mod native;
mod platform;
mod printer;
mod private_names;
pub mod receipt;
mod registry;
mod scoped;
mod shadowed;
mod stamps;
mod till;
mod tones;
mod unconfigured;
mod unresolved;
mod wording;

#[macro_export]
macro_rules! sku {
    ($value:expr) => {
        $crate::catalog::Item::new($value)
    };
}
