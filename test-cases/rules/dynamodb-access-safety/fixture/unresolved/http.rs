async fn fetch(request: reqwest::RequestBuilder, params: Params) {
    request.query(&params).send().await;
}
