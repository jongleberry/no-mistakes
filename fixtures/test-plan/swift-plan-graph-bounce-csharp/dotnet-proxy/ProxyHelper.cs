using System.Net.Http;

namespace DotnetProxy;

public static class ProxyHelper
{
    public static async System.Threading.Tasks.Task FetchThroughHelper()
    {
        var http = new HttpClient();
        _ = await http.GetAsync("/api/items/2");
    }
}
