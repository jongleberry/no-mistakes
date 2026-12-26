using ShopClient;
using Xunit;

namespace ShopClientTests;

public class LocalHelperTests
{
    [Fact]
    public void ReturnsLabel()
    {
        _ = new LocalHelper().Label();
    }
}
