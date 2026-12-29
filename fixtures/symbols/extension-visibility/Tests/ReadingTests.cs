using Xunit;
namespace Meters.Tests;
public class ReadingTests
{
    [Fact]
    public void ReadsFromParentNamespace() => Assert.Equal(3, 3.Read());
}
