pub struct TraitClient;

impl Default for TraitClient {
    fn default() -> Self {
        TraitClient
    }
}

pub trait Describe {
    fn describe(&self) -> u8;

    fn label(&self) -> u8 {
        3
    }
}

impl Describe for TraitClient {
    fn describe(&self) -> u8 {
        2
    }
}
