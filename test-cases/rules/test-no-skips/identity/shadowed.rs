use other::actix_rt;
use other::async_std;
use other::rstest;
use other::tokio;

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
