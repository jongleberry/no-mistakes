pub struct Badge;

impl Badge {
    pub fn new() -> Self {
        Self
    }

    pub(crate) fn internal_new() -> Self {
        Self
    }

    pub fn label(&self) -> &'static str {
        "ok"
    }
}
