class Handler : CustomBase {
    [HttpGet]
    public Task Run(HttpClient http) => http.GetAsync("/items");
}
