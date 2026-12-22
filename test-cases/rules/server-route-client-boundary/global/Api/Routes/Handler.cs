public class Handler {
    [HttpGet]
    public Task Run(HttpClient client) => client.GetAsync("/items");
}
