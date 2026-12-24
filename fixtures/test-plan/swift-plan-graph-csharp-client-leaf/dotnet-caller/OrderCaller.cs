using System.Net.Http;

namespace DotnetCaller;

public static class OrderCaller
{
    public static async System.Threading.Tasks.Task FetchOrder()
    {
        var http = new HttpClient();
        _ = await http.GetAsync("/api/orders/1");
    }
}
