using Latin1Client;
using Xunit;

namespace Latin1Tests;

public class Latin1ApiClientTests
{
    [Fact]
    public void LoadsLatin1()
    {
        _ = new Latin1ApiClient();
    }
}
