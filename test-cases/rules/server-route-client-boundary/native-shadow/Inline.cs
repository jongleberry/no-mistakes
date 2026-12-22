var app = WebApplication.Create();
app.MapGroup("/items").RequireCors().WithMetadata(metadata).CacheOutput().MapGet("/", List);
