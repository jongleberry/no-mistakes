public static class Reports {
    public static void Map(WebApplication app) {
        app.MapGet("/files/{**path}", Handlers.Download);
        app.MapGet("/folders/{folder?}/{**path}", Handlers.Folder);
        app.MapGet("/constraints/{id:regex(^a{{2}}$)?}", Handlers.Constraint);
        app.MapGet("/complex/{name}.{ext?}", Handlers.Complex);
        app.MapGet("/reports/{id:int?}", Handlers.Find);
    }

    public static void Load(HttpClient client, string suffix) {
        client.GetFromJsonAsync<Report>("/reports/42");
        client.GetFromJsonAsync<List<Report>>("/reports?filter=recent");
        client.GetAsync("/files");
        client.GetAsync("/files/monthly/report.csv");
        client.GetAsync("/constraints");
        client.GetAsync("/constraints/aa");
        client.GetFromJsonAsync<List<(int Id, string Name)>>("/pairs");
        client.GetFromJsonAsync<Report>("/ignored" + suffix);
    }
}
