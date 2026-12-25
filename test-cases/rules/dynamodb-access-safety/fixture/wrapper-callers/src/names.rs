use aws_sdk_dynamodb::{types::AttributeValue, Client};

async fn fetch(client: &Client) {
    let _ = client.get_item().table_name("t").key("tenantId", AttributeValue::S(tenant())).send().await;
}

pub struct Repository;
impl Repository {
    async fn load(&self, client: &Client) {
        let _ = client.get_item().table_name("t").key("tenantId", AttributeValue::S(tenant())).send().await;
    }
}

#[cfg(test)]
async fn pick(client: &Client) {
    let _ = client.get_item().table_name("t").key("tenantId", AttributeValue::S(tenant())).send().await;
}
#[cfg(not(test))]
async fn pick(client: &Client) {
    other::pick(client).await;
}

mod imports {
    use elsewhere::fetch;

    pub async fn imported() {
        fetch().await; // report: unanalyzable
    }
}

mod own {
    async fn fetch() {}

    pub async fn same_name() {
        fetch().await; // report: unanalyzable
    }
}

pub async fn hidden(fetch: fn() -> Other) {
    fetch().await; // report: unanalyzable
}

pub async fn closure() {
    let fetch = || other();
    fetch().await; // report: unanalyzable
}

pub async fn block_function() {
    async fn fetch() {}
    fetch().await; // report: unanalyzable
}

pub async fn method_name() {
    use elsewhere::load;
    load().await; // report: unanalyzable
}

pub async fn duplicated(client: &Client) {
    pick(client).await; // report: unanalyzable
}

pub async fn defined_here(client: &Client) {
    fetch(client).await;
}
