var builder = WebApplication.CreateEmptyBuilder(new WebApplicationOptions());
var app = builder.Build();
var group = app.MapGroup("/items").RequireRateLimiting("p").WithSummary("Items");
group.MapGet("/", List);
