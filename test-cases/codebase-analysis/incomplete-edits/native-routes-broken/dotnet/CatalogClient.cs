using System.Net.Http;

namespace Catalog.Tests;

public static class CatalogClient
{
    public static void Load(HttpClient client)
    {
        client.GetAsync("/api/items");
    }
}
