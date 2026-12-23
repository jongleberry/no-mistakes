use proc_macro::TokenStream;

#[proc_macro]
pub fn mark(input: TokenStream) -> TokenStream {
    input
}
