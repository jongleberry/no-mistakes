using ShopClient;
using Xunit;

namespace ShopClientTests;

public class CleanClientTests
{
    [Fact]
    public void LoadsClean()
    {
        _ = new CleanClient();
    }
}
