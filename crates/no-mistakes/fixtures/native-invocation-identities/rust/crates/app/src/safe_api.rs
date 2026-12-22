pub struct Client;
pub struct ClientBuilder;

impl ClientBuilder {
    pub fn send(&self) {}
}

impl Client {
    pub fn new() -> Self {
        Client
    }

    pub fn builder() -> ClientBuilder {
        ClientBuilder
    }

    pub fn try_new() -> Result<Self, ()> {
        Ok(Client)
    }

    pub fn send(&self) {}
}

pub fn run() {}
