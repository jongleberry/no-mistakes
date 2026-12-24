use crate::trait_api::*;

pub fn calls_trait_impl_assoc() {
    TraitClient::default();
}

pub fn calls_trait_impl_method() {
    let client = TraitClient::default();
    client.describe();
}

pub fn calls_trait_default_method() {
    Describe::label(&TraitClient);
}
