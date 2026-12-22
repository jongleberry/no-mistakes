// Barrel re-export & glob re-export cases.

pub mod barrel_always {
    #[allow(unused_imports)]
    pub use crate::providers::b_always_glob::*;
    pub use crate::providers::b_always_direct::b_always;
}

pub mod barrel_cfg_reexport {
    #[allow(unused_imports)]
    pub use crate::providers::b_cfg_glob::*;
    #[cfg(feature = "alt")]
    pub use crate::providers::b_cfg_direct::b_cfg;
}

pub mod barrel_cfg_own {
    #[allow(unused_imports)]
    pub use crate::providers::b_cfg_own_glob::*;
    #[cfg(feature = "alt")]
    pub fn b_cfg_own() -> i32 { 2 }
}

pub mod barrel_uw_glob {
    #[cfg(unix)]
    pub use crate::providers::b_uw_unix::*;
    #[cfg(windows)]
    pub use crate::providers::b_uw_win::*;
}

pub mod barrel_mid_glob {
    #[cfg(unix)]
    pub use crate::providers::b_thru_unix::*;
    #[cfg(windows)]
    pub use crate::providers::b_thru_win::*;
}

// Explicit re-export through a glob must keep EVERY cfg alternative, not just the first.
pub mod barrel_explicit_thru_glob {
    pub use super::barrel_mid_glob::b_thru;
}
