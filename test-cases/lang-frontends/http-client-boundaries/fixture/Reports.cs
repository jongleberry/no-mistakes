public static class Reports {
    public static void Map(WebApplication app) {
        app.MapGet("/files/{**path}", Handlers.Download);
        app.MapGet("/folders/{folder?}/{**path}", Handlers.Folder);
        app.MapGet("/slugs/{slug:regex(^[^/]+$)?}", Handlers.Slug);
        app.MapGet("/constraints/{id:regex(^a{{2}}$)?}", Handlers.Constraint);
        app.MapGet("/complex/{name}.{ext?}", Handlers.Complex);
        app.MapGet("/reports/{id:int?}", Handlers.Find);
    }

    private const string Docs = """
        café: client.GetFromJsonAsync<Report>("/ignored-raw-string");
        new HttpRequestMessage(HttpMethod.Get, "/ignored-message-example");
        """;

    public static void Load(HttpClient client, string suffix) {
        client.GetFromJsonAsync<Report>("/reports/42");
        client.GetFromJsonAsync<List<Report>>("/reports?filter=recent");
        client.GetAsync("/files");
        client.GetAsync("/files/monthly/report.csv");
        client.GetAsync("/constraints");
        client.GetAsync("/constraints/aa");
        client.GetFromJsonAsync<List<(int Id, string Name)>>("/pairs");
        client.GetAsync("/slugs");
        client.GetAsync("/slugs/abc");
        client.GetFromJsonAsync<Report>(BuildUrl<Report>("/ignored-nested"));
        client.GetFromJsonAsync<Report>("/ignored" + suffix);
        client.GetFromJsonAsync<Report>("/ignored-escaped?x=\")" + suffix);
        client.GetFromJsonAsync<Report>("/escaped-query?x=\")");
        _ = new HttpRequestMessage(HttpMethod.Get, "/ignored-message?x=\")" + suffix);
        _ = new HttpRequestMessage(HttpMethod.Get, "/message-query?x=\")");
        client.GetFromJsonAsync<Report>("/ignored-path\u002fchild?x=\")");
        _ = new HttpRequestMessage(HttpMethod.Get, "/ignored-message-path/\"hello\"");
    }
}
