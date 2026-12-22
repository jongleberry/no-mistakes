var app = WebApplication.Create();
app.MapGet("/items", (HttpClient http) => http.GetAsync("https://example.invalid"));
