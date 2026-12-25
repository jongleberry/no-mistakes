use crate::models::Config;

impl From<u8> for Config {
    fn from(level: u8) -> Self {
        Config { level }
    }
}

pub trait Validate {
    fn validate(&self) -> bool;
}

impl Validate for Config {
    fn validate(&self) -> bool {
        self.level > 0
    }
}

pub fn parses() -> bool {
    let config = Config::from(2);
    config.validate()
}

pub union Raw {
    pub byte: u8,
}

impl Default for Raw {
    fn default() -> Self {
        Raw { byte: 0 }
    }
}

macro_rules! declare {
    ($name:ident) => {
        pub struct $name;
    };
}

declare!(Generated);

impl Default for Generated {
    fn default() -> Self {
        Generated
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn converts() {
        let config = Config::from(1);
        assert!(config.validate());
    }

    #[test]
    fn builds_a_union() {
        Raw::default();
    }

    #[test]
    fn builds_a_generated_type() {
        Generated::default();
    }
}
