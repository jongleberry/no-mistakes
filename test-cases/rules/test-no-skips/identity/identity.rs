use actix_rt;
use async_std;
use rstest;
use tokio;

#[actix_rt::test]
#[ignore]
async fn ignored_actix_rt() {}

#[async_std::test]
#[ignore]
async fn ignored_async_std() {}

#[rstest]
#[ignore]
fn ignored_rstest() {}

#[tokio::test]
#[ignore]
async fn ignored_tokio() {}

mod shim {
    pub use actix_rt;
    pub use async_std;
    pub use rstest;
    pub use tokio;
}

#[shim::actix_rt::test]
#[ignore]
async fn reexported_actix_rt() {}

#[shim::async_std::test]
#[ignore]
async fn reexported_async_std() {}

#[shim::rstest]
#[ignore]
fn reexported_rstest() {}

#[shim::tokio::test]
#[ignore]
async fn reexported_tokio() {}

mod private_shim {
    use tokio;
}

#[private_shim::tokio::test]
#[ignore]
async fn inaccessible_tokio() {}
