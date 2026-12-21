using static AppFactory;

var app = MakeApp();
app.MapGet("/items", handler);
