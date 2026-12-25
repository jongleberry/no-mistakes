pub struct Smtp {
    host: String,
}

impl Smtp {
    pub fn config(&self) -> &str {
        &self.host
    }
}
