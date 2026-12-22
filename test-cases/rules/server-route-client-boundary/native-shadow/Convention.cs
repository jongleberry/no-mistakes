var app = WebApplication.Create();
app.MapGroup("/x").HasApiVersion(1).MapGet(path, handler);
