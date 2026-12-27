pub mod tools;
pub mod catalog {
    pub use crate::tools::*;
}
pub mod api {
    pub use crate::catalog::plant as crop;
}
mod consumer;
pub mod nursery {
    pub use crate::tools::*;
    pub struct plant;
    impl plant {
        pub fn unused() {}
    }
}
pub mod seasonal {
    #[cfg(feature = "local")]
    pub mod plant {
        pub fn prune() {}
    }
    #[cfg(not(feature = "local"))]
    pub use crate::tools::*;
}
pub mod orchard {
    pub use crate::seasonal::plant;
}
mod greenhouse {
    use crate::api::*;

    pub fn run() {
        crop::repot();
    }
}
mod branches;
mod private_garden {
    pub const NAME: &str = "garden";
    mod plant {
        pub fn trim() {}
    }
}
mod indoor {
    pub const NAME: &str = "garden";
    pub mod plant {
        pub fn grow() {}
    }
}
mod external {
    pub use crate::tools::*;
    pub use std::time::Duration as plant;
}
pub fn duration() {
    use crate::external::plant;
    let _ = plant::default();
}
