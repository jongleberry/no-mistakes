using System.Net.Http;

namespace Api.CustomMapFolder;

public class CustomFolderClient
{
    public Task FetchAsync(HttpClient http, string url) => http.GetAsync(url);
}
