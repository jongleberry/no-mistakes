class Base {
    protected IHttpClientFactory _factory;
    protected IHttpClientFactory Factory { get; }
    protected WebApplication App { get; }
}
partial class PartialRoutes {
    private IHttpClientFactory http;
}
