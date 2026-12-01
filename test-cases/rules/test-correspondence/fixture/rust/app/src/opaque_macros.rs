pub const VALUE: usize = 1;

#[cfg(test)]
mod tests {
    macro_rules! matches {
        ($($ignored:tt)*) => { () };
    }

    macro_rules! vec {
        ($($ignored:tt)*) => { () };
    }

    #[test]
    fn opaque_macro_tokens_do_not_prove_a_subject() {
        matches!(=> super::VALUE);
        matches!(super::VALUE => _);
        matches!(0, => super::VALUE);
        matches!(0, 0 if => super::VALUE);
        matches!(0, 0 => super::VALUE);
        vec!(=> super::VALUE);
        vec!(super::VALUE => 1);
        vec!(0; => super::VALUE);
    }
}
