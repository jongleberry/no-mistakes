pub mod helper;
pub use helper::*;

pub fn expand() -> proc_macro2::TokenStream {
    quote::quote! {
        include!("../../kit/src/quoted.rs");
    }
}
