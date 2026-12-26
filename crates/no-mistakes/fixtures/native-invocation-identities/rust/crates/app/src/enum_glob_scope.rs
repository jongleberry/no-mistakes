pub enum Token {
    Plus,
    Minus(u8),
}

pub fn scan(text: &str) -> Token {
    if text == "+" {
        Token::Plus
    } else {
        Token::Minus(1)
    }
}

#[allow(non_snake_case)]
pub fn Minus(_value: u8) {}

pub mod checks {
    use super::*;

    pub fn reads_plus() -> bool {
        use Token::*;
        match scan("+") {
            Plus => true,
            Minus(_) => false,
        }
    }

    pub fn calls_variant_name() -> Token {
        use Token::*;
        Minus(1)
    }
}
