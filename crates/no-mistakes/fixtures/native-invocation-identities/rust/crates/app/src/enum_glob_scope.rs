pub enum Token {
    Plus,
    Minus,
}

pub fn scan(text: &str) -> Token {
    if text == "+" {
        Token::Plus
    } else {
        Token::Minus
    }
}

pub fn Minus() {}

pub mod checks {
    use super::*;

    pub fn reads_plus() -> bool {
        use Token::*;
        match scan("+") {
            Plus => true,
            Minus => false,
        }
    }

    pub fn calls_variant_name() {
        use Token::*;
        Minus();
    }
}
