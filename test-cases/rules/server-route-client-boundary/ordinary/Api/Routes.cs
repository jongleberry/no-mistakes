using System.Net.Http;
class Routes : BaseRoutes {
    void Register(WebApplication app, HttpClient fallback) {
        app.MapGet("/items/{id}", async (HttpContext ctx) => {
            var id = ctx.Request.RouteValues["id"];
            var name = ctx.Request.Query["name"].ToString();
            var limit = ctx.Request.Query["limit"].ToString();
            var path = ctx.Request.Path.ToString();
            var header = ctx.Request.Headers.Accept.ToString();
            var host = Environment.GetEnvironmentVariable("HOST");
            var port = Environment.GetEnvironmentVariable("PORT");
            var map = new Dictionary<string, string>();
            map.TryGetValue(name, out var label);
            var item = await Cache.GetAsync(name);
            await Store.DeleteAsync(id);
            await Repository.GetAsync(id);
            await Repository.PostAsync(item);
            await Mediator.Send(new FindItem(id));
            await Queue.SendAsync(item);
            await Cache.RemoveAsync(name);
            return Results.Ok(item);
        }).WithName("Items").RequireAuthorization();
    }
}
