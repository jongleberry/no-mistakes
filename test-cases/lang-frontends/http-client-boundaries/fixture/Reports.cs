public static class Reports {
    public static void Map(WebApplication app) {
        app.MapGet("/files/{**path}", Handlers.Download);
        app.MapGet("/reports/{id:int?}", Handlers.Find);
    }

    public static void Load(HttpClient client, string suffix) {
        client.GetFromJsonAsync<Report>("/reports/42");
        client.GetFromJsonAsync<List<Report>>("/reports?filter=recent");
        client.GetAsync("/files");
        client.GetAsync("/files/monthly/report.csv");
        client.GetFromJsonAsync<Report>("/ignored" + suffix);
    }
}
