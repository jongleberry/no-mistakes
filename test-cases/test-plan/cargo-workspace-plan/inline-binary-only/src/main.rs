mod config;

fn main() {
    std::process::exit(config::code());
}

#[cfg(test)]
mod tests {
    #[test]
    fn exits() {
        assert_eq!(super::config::code(), 2);
    }
}
