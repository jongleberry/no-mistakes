using System.Net.Http;
using Xunit;

namespace Catalog.Tests;

public class CatalogTests
{
    [Fact]
    public void LoadsItems()
    {
        CatalogClient.Load(new HttpClient());
    }
}
