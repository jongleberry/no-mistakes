mod hidden_pair {
    #[cfg(feature = "alt")]
    fn pulse() -> u8 {
        1
    }
    #[cfg(not(feature = "alt"))]
    fn pulse() -> u8 {
        2
    }

    pub mod tests {
        use super::*;

        pub fn calls_parent() -> u8 {
            pulse()
        }
    }
}

mod public_fallback {
    pub fn pulse() -> u8 {
        3
    }
}

mod visible_pair {
    #[cfg(feature = "alt")]
    pub fn pulse() -> u8 {
        4
    }
    #[cfg(not(feature = "alt"))]
    pub fn pulse() -> u8 {
        5
    }
}

pub fn resolves_outer_past_private_cfg_pair() -> u8 {
    use public_fallback::*;
    {
        use hidden_pair::*;
        pulse()
    }
}

pub fn blocked_by_public_cfg_pair() -> u8 {
    use public_fallback::*;
    {
        use visible_pair::*;
        pulse()
    }
}
