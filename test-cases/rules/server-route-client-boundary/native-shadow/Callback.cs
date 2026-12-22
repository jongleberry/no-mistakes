var app = WebApplication.CreateBuilder(args).Build();
app.UseEndpoints((other) => { other.MapGet("/block", CreateOrder); });
