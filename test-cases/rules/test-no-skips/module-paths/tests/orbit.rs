mod bridge;
mod visible;
mod hidden;

#[bridge::probe]
#[ignore]
async fn sibling() {}

#[bridge::decoy]
#[ignore]
async fn unrelated() {}

#[visible::test]
#[ignore]
async fn exported() {}

#[hidden::test]
#[ignore]
async fn private() {}

#[visible::main]
#[ignore]
async fn other_attribute() {}
