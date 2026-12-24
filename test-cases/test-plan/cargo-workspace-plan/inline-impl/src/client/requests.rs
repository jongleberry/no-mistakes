use super::Client;

impl Client {
    pub fn url(&self) -> String {
        format!("v{}", base())
    }
}

fn base() -> i32 {
    1
}

#[cfg(test)]
mod tests {
    #[test]
    fn is_positive() {
        assert!(super::base() > 0);
    }
}
