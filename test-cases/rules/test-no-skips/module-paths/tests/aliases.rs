#[path = "shared.rs"]
mod first;
#[path = "shared.rs"]
mod second;
#[first::probe]
#[ignore]
async fn original() {}

#[second::probe]
#[ignore]
async fn repeated() {}

#[second::other]
#[ignore]
async fn unrelated_alias() {}
