namespace Api.Routes;

public class UnrelatedStore
{
    public Task<string> GetAsync(string key) => Task.FromResult(key);

    public Task RunAsync(UnrelatedStore store) => store.GetAsync("/api/orders");
}
