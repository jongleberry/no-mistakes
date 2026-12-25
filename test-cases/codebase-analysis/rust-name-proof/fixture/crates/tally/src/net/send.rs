use super::Client;

impl Client {
    pub fn send(&self) {}
}

// `listing.rs` imports `Client` and calls `Vec::new()`, not this.
impl Client {
    pub fn new() -> Self {
        Client
    }
}
