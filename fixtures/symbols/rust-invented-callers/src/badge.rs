pub struct Badge;

impl Badge {
    pub fn new() -> Self {
        Self
    }

    pub fn label(&self) -> &'static str {
        "ok"
    }
}
