pub fn q(n: Ident) -> TokenStream {
    quote::quote! { if #n { 1 } else { 2 } }
}
