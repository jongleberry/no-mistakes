mod lib;

fn main() {
    assert_eq!(lib::VALUE, 1);
}

#[cfg(test)]
mod tests {
    #[test]
    fn calls_main() {
        super::main();
    }
}
